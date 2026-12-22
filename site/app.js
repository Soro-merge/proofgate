'use strict';

const MANIFEST_SCHEMA = 'proofgate-dashboard/1';
const MANIFEST_URL = 'data/manifest.json';
const SEVERITIES = ['high', 'medium', 'low'];

const KIND_META = {
  scan: { label: 'Scan report', short: 'Scan', heading: 'Scan findings' },
  attestation: { label: 'Attestation', short: 'Attestation', heading: 'Attestation details' },
  'verify-mismatch': { label: 'Verification mismatch', short: 'Verify mismatch', heading: 'Verification mismatch' },
  'wasm-diff': { label: 'Wasm interface diff', short: 'Wasm diff', heading: 'Wasm interface diff' },
};

const RECEIPT_FIELDS = [
  ['schema_version', 'Schema version'],
  ['network', 'Network'],
  ['registry', 'Registry'],
  ['contract_id', 'Contract ID'],
  ['admin_id', 'Admin ID'],
  ['wasm_hash', 'Wasm hash'],
  ['report_digest', 'Report digest'],
  ['tool_binary_hash', 'Tool binary hash'],
  ['tool_version', 'Tool version'],
  ['severity_counts', 'Severity counts'],
  ['verdict', 'Verdict'],
];

const DETAIL_ARTIFACTS = {
  scan: [{ role: 'report', type: 'json' }],
  attestation: [
    { role: 'report', type: 'json' },
    { role: 'receipt', type: 'json' },
    { role: 'verify', type: 'text', optional: true },
  ],
  'verify-mismatch': [
    { role: 'receipt', type: 'json' },
    { role: 'verify', type: 'text' },
  ],
  'wasm-diff': [{ role: 'diff', type: 'json' }],
};

const viewEl = document.getElementById('view');
const bannerEl = document.getElementById('global-error');
const mainEl = document.getElementById('main-content');
const skipLink = document.querySelector('.skip-link');

let manifestPromise = null;
let routeToken = 0;
let hasRendered = false;

/* ---------- DOM and formatting helpers ---------- */

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = String(text);
  return node;
}

function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value) {
  return typeof value === 'string' && value.trim() !== '';
}

function errorMessage(error) {
  if (error instanceof Error && error.message) return error.message;
  return 'An unexpected error occurred.';
}

function clearBanner() {
  bannerEl.hidden = true;
  bannerEl.textContent = '';
}

function showBanner(message) {
  bannerEl.textContent = message;
  bannerEl.hidden = false;
}

function badge(text, variant) {
  return el('span', `badge badge-${variant}`, text);
}

function verdictBadge(verdict) {
  if (verdict === 'pass') return badge('PASS', 'pass');
  if (verdict === 'fail') return badge('FAIL', 'fail');
  return badge('UNAVAILABLE', 'neutral');
}

function pluralize(count, singular, plural) {
  return count === 1 ? singular : plural;
}

function formatCount(value) {
  return typeof value === 'number' && Number.isFinite(value) ? value.toLocaleString('en-US') : '—';
}

function formatBytes(value) {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0
    ? `${value.toLocaleString('en-US')} bytes`
    : 'not recorded';
}

function shortHash(value, length = 12) {
  if (!isNonEmptyString(value)) return 'not recorded';
  const trimmed = value.trim();
  return trimmed.length > length ? `${trimmed.slice(0, length)}…` : trimmed;
}

function normalizeVerdict(value, context) {
  if (value === 'pass' || value === 'fail') return value;
  throw new Error(`${context} must be "pass" or "fail".`);
}

function displayValue(value) {
  if (value === null || value === undefined || value === '') return null;
  if (typeof value === 'string') return value;
  if (typeof value === 'number' || typeof value === 'boolean') return String(value);
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

function humanizeKey(key) {
  const spaced = key.replace(/_/g, ' ').trim();
  return spaced ? spaced.charAt(0).toUpperCase() + spaced.slice(1) : key;
}

function setPageTitle(title) {
  document.title = title;
}

function finishNavigation(shouldFocus) {
  if (typeof window.scrollTo === 'function') window.scrollTo(0, 0);
  if (shouldFocus && typeof mainEl.focus === 'function') {
    mainEl.focus({ preventScroll: true });
  }
}

/* ---------- Artifact paths and fetching ---------- */

function isSafeDataPath(path) {
  if (typeof path !== 'string' || !path.startsWith('data/')) return false;
  if (path.includes('\\') || path.includes('?') || path.includes('#')) return false;
  const segments = path.split('/');
  if (segments.length < 2) return false;
  return segments.every((segment) => segment !== '' && segment !== '.' && segment !== '..');
}

function artifactLabel(artifact) {
  if (isNonEmptyString(artifact.label)) return artifact.label;
  if (isNonEmptyString(artifact.path)) return artifact.path;
  return 'artifact';
}

function getArtifacts(bundle) {
  return Array.isArray(bundle.artifacts) ? bundle.artifacts.filter(isRecord) : [];
}

function findArtifact(bundle, role) {
  return getArtifacts(bundle).find((artifact) => artifact.role === role) || null;
}

function requireArtifact(bundle, role) {
  const artifact = findArtifact(bundle, role);
  if (!artifact) throw new Error(`No "${role}" artifact is listed for this bundle.`);
  return artifact;
}

async function fetchArtifactText(artifact) {
  const label = artifactLabel(artifact);
  if (!isSafeDataPath(artifact.path)) {
    throw new Error(`${label}: path must be a relative file under data/.`);
  }
  let response;
  try {
    response = await fetch(artifact.path, { cache: 'no-store' });
  } catch {
    throw new Error(`${label}: network request failed.`);
  }
  if (!response.ok) {
    throw new Error(`${label}: HTTP ${response.status}.`);
  }
  try {
    return await response.text();
  } catch {
    throw new Error(`${label}: could not read the response body.`);
  }
}

async function fetchArtifactJson(artifact) {
  const label = artifactLabel(artifact);
  const text = await fetchArtifactText(artifact);
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error(`${label}: response is not valid JSON.`);
  }
  if (!isRecord(data)) throw new Error(`${label}: expected a JSON object.`);
  return data;
}

/* ---------- Manifest ---------- */

async function fetchManifest() {
  let response;
  try {
    response = await fetch(MANIFEST_URL, { cache: 'no-store' });
  } catch {
    throw new Error('Could not reach data/manifest.json. Check your connection and try again.');
  }
  if (!response.ok) {
    throw new Error(`Could not load data/manifest.json (HTTP ${response.status}).`);
  }
  let text;
  try {
    text = await response.text();
  } catch {
    throw new Error('Could not read data/manifest.json from the server.');
  }
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error('data/manifest.json is not valid JSON.');
  }
  return validateManifest(data);
}

function validateManifest(data) {
  if (!isRecord(data)) throw new Error('Manifest is not a JSON object.');
  if (data.schema_version !== MANIFEST_SCHEMA) {
    const found = isNonEmptyString(data.schema_version) ? `"${data.schema_version}"` : 'missing';
    throw new Error(`Unsupported manifest schema (${found}); expected "${MANIFEST_SCHEMA}".`);
  }
  if (!Array.isArray(data.bundles)) throw new Error('Manifest is missing a bundles array.');

  const seen = new Set();
  const bundles = data.bundles.map((bundle, index) => {
    if (!isRecord(bundle) || !isNonEmptyString(bundle.id)) {
      throw new Error(`Manifest bundle #${index + 1} is missing a string id.`);
    }
    if (seen.has(bundle.id)) {
      throw new Error(`Manifest contains duplicate bundle id "${bundle.id}".`);
    }
    seen.add(bundle.id);
    return bundle;
  });

  return { ...data, bundles };
}

function loadManifest() {
  if (!manifestPromise) {
    manifestPromise = fetchManifest().catch((error) => {
      manifestPromise = null;
      throw error;
    });
  }
  return manifestPromise;
}

/* ---------- Artifact parsers ---------- */

function parseScanReport(data, label) {
  if (!Array.isArray(data.findings)) throw new Error(`${label}: missing a findings array.`);
  const findings = data.findings.map((finding, index) => {
    if (!isRecord(finding)) throw new Error(`${label}: finding #${index + 1} is not an object.`);
    return finding;
  });
  const verdict = normalizeVerdict(data.verdict, `${label}: report verdict`);
  return {
    findings,
    summary: isRecord(data.summary) ? data.summary : {},
    verdict,
    reportDigest: isNonEmptyString(data.report_digest) ? data.report_digest : '',
  };
}

function parseWasmDiff(data, label) {
  if (!Array.isArray(data.changes)) throw new Error(`${label}: missing a changes array.`);
  const changes = data.changes.map((change, index) => {
    if (!isRecord(change)) throw new Error(`${label}: change #${index + 1} is not an object.`);
    return change;
  });
  const verdict = normalizeVerdict(data.verdict, `${label}: diff verdict`);
  return {
    changes,
    verdict,
    baselineSha256: isNonEmptyString(data.baseline_sha256) ? data.baseline_sha256 : '',
    candidateSha256: isNonEmptyString(data.candidate_sha256) ? data.candidate_sha256 : '',
  };
}

function parseReceipt(data, label) {
  const verdict = normalizeVerdict(data.verdict, `${label}: receipt verdict`);
  return { receipt: data, verdict };
}

function parseVerifyLog(text, label) {
  const lines = text.replace(/\r\n?/g, '\n').split('\n').filter((line) => line.trim() !== '');
  if (lines.length === 0) throw new Error(`${label}: verification log is empty.`);
  const conclusion = lines[lines.length - 1].trim();
  let status = null;
  if (conclusion.startsWith('VERIFIED:')) status = 'verified';
  else if (conclusion.startsWith('MISMATCH:')) status = 'mismatch';
  if (!status) {
    throw new Error(`${label}: verification log does not end with VERIFIED: or MISMATCH:.`);
  }
  return { lines, status, conclusion };
}

function summaryCount(report, key) {
  const value = report.summary[key];
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  return report.findings.filter((finding) => finding.severity === key).length;
}

function summaryFilesScanned(report) {
  const value = report.summary.files_scanned;
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

/* ---------- Home: bundle cards ---------- */

async function loadCardSummary(bundle) {
  if (bundle.kind === 'scan') {
    const artifact = requireArtifact(bundle, 'report');
    const report = parseScanReport(await fetchArtifactJson(artifact), artifactLabel(artifact));
    const count = report.findings.length;
    return { verdict: report.verdict, stat: `${count} ${pluralize(count, 'finding', 'findings')}` };
  }

  if (bundle.kind === 'attestation') {
    const receiptArtifact = requireArtifact(bundle, 'receipt');
    const verifyArtifact = findArtifact(bundle, 'verify');
    const [receiptData, verifyText] = await Promise.all([
      fetchArtifactJson(receiptArtifact),
      verifyArtifact ? fetchArtifactText(verifyArtifact) : Promise.resolve(null),
    ]);
    const receipt = parseReceipt(receiptData, artifactLabel(receiptArtifact));
    if (!verifyArtifact) return { verdict: receipt.verdict, stat: 'receipt' };

    const verify = parseVerifyLog(verifyText, artifactLabel(verifyArtifact));
    const verified = verify.status === 'verified';
    return {
      verdict: receipt.verdict === 'pass' && verified ? 'pass' : 'fail',
      stat: verified ? 'receipt · verified' : 'receipt · mismatch',
    };
  }

  if (bundle.kind === 'verify-mismatch') {
    const artifact = requireArtifact(bundle, 'verify');
    const verify = parseVerifyLog(await fetchArtifactText(artifact), artifactLabel(artifact));
    const rejected = verify.status === 'mismatch';
    return { verdict: rejected ? 'fail' : 'pass', stat: rejected ? 'receipt rejected' : 'receipt verified' };
  }

  if (bundle.kind === 'wasm-diff') {
    const artifact = requireArtifact(bundle, 'diff');
    const diff = parseWasmDiff(await fetchArtifactJson(artifact), artifactLabel(artifact));
    const count = diff.changes.length;
    return { verdict: diff.verdict, stat: `${count} ${pluralize(count, 'change', 'changes')}` };
  }

  throw new Error(`Unsupported bundle kind "${String(bundle.kind)}".`);
}

function createBundleCard(bundle) {
  const item = el('li', 'bundle-item');
  const card = el('a', 'bundle-card');
  card.href = `#/${encodeURIComponent(bundle.id)}`;
  card.setAttribute('aria-busy', 'true');

  const top = el('div', 'card-top');
  const meta = KIND_META[bundle.kind];
  const kindLabel = meta ? meta.short : (isNonEmptyString(bundle.kind) ? bundle.kind : 'Unknown kind');
  top.append(el('span', 'kind-chip', kindLabel));

  const verdictEl = badge('CHECKING', 'neutral');
  top.append(verdictEl);

  card.append(top);
  card.append(el('h3', 'card-title', isNonEmptyString(bundle.title) ? bundle.title : bundle.id));
  if (isNonEmptyString(bundle.summary)) card.append(el('p', 'card-summary', bundle.summary));

  const foot = el('div', 'card-foot');
  const statEl = el('span', 'card-stat', 'Loading artifact…');
  const action = el('span', 'card-action', 'View details →');
  action.setAttribute('aria-hidden', 'true');
  foot.append(statEl, action);
  card.append(foot);

  const errorEl = el('p', 'card-error');
  errorEl.hidden = true;
  card.append(errorEl);

  item.append(card);
  return { item, refs: { card, verdictEl, statEl, errorEl } };
}

function applyCardResult(refs, result) {
  refs.card.setAttribute('aria-busy', 'false');
  refs.verdictEl.className = `badge badge-${result.verdict}`;
  refs.verdictEl.textContent = result.verdict.toUpperCase();
  refs.statEl.hidden = false;
  refs.statEl.textContent = result.stat;
  refs.errorEl.hidden = true;
}

function applyCardError(refs, message) {
  refs.card.setAttribute('aria-busy', 'false');
  refs.card.classList.add('bundle-card-error');
  refs.verdictEl.className = 'badge badge-neutral';
  refs.verdictEl.textContent = 'NO VERDICT';
  refs.statEl.hidden = true;
  refs.errorEl.hidden = false;
  refs.errorEl.textContent = `Verdict unavailable — ${message}`;
}

async function hydrateCards(cards, token) {
  const failures = (await Promise.all(cards.map(async ({ bundle, refs }) => {
    try {
      const summary = await loadCardSummary(bundle);
      if (token !== routeToken) return null;
      applyCardResult(refs, summary);
      return null;
    } catch (error) {
      const message = errorMessage(error);
      if (token !== routeToken) return null;
      applyCardError(refs, message);
      return message;
    }
  }))).filter(Boolean);

  if (token !== routeToken || failures.length === 0) return;
  const noun = failures.length === 1 ? 'verdict' : 'verdicts';
  showBanner(`${failures.length} bundle ${noun} could not be loaded: ${failures.join(' ')}`);
}

/* ---------- Home view ---------- */

function buildInfoItem(label, value, fullValue) {
  const item = el('div');
  item.append(el('dt', null, label));
  const dd = el('dd');
  if (value) {
    const code = el('code', null, value);
    if (fullValue) code.title = fullValue;
    dd.append(code);
  } else {
    dd.append(el('span', 'missing', 'not recorded'));
  }
  item.append(dd);
  return item;
}

function renderHome(manifest, token, shouldFocus) {
  setPageTitle('Proofgate — read-only upgrade safety dashboard');

  const frag = document.createDocumentFragment();

  const hero = el('section', 'hero');
  hero.setAttribute('aria-labelledby', 'hero-title');
  const title = el('h1', 'hero-title', 'Proofgate');
  title.id = 'hero-title';
  hero.append(
    el('p', 'eyebrow', 'Soroban upgrade safety'),
    title,
    el('p', 'hero-subtitle', 'A read-only dashboard of real guard outputs generated at build time — source scans, attestation receipts, independent verification, and compiled wasm interface diffs.'),
  );
  const heroBadges = el('div', 'hero-badges');
  heroBadges.append(
    badge('READ-ONLY', 'readonly badge-xl'),
    el('span', 'hero-note', 'Static site · No wallet · No write endpoints'),
  );
  hero.append(heroBadges);
  frag.append(hero);

  const buildPanel = el('section', 'panel build-panel');
  buildPanel.setAttribute('aria-labelledby', 'build-heading');
  const buildHeading = el('h2', 'panel-title', 'Build information');
  buildHeading.id = 'build-heading';
  const buildGrid = el('dl', 'build-grid');
  buildGrid.append(buildInfoItem('Tool version', isNonEmptyString(manifest.tool_version) ? manifest.tool_version : ''));
  buildGrid.append(buildInfoItem('Guard binary SHA-256', shortHash(manifest.guard_binary_sha256), manifest.guard_binary_sha256));
  if (isNonEmptyString(manifest.source_commit)) {
    buildGrid.append(buildInfoItem('Source commit', shortHash(manifest.source_commit), manifest.source_commit));
  }
  buildPanel.append(buildHeading, buildGrid);
  frag.append(buildPanel);

  const section = el('section', 'bundles-section');
  section.setAttribute('aria-labelledby', 'bundles-heading');
  const head = el('div', 'section-head');
  const heading = el('h2', 'section-title', 'Evidence bundles');
  heading.id = 'bundles-heading';
  const count = manifest.bundles.length;
  head.append(heading, el('span', 'count-pill', `${count} ${pluralize(count, 'bundle', 'bundles')}`));
  section.append(head);

  const cards = [];
  if (count === 0) {
    section.append(el('p', 'empty-state empty-state-neutral', 'No evidence bundles are recorded in this build.'));
  } else {
    const grid = el('ul', 'bundle-grid');
    for (const bundle of manifest.bundles) {
      const { item, refs } = createBundleCard(bundle);
      grid.append(item);
      cards.push({ bundle, refs });
    }
    section.append(grid);
  }
  frag.append(section);

  viewEl.replaceChildren(frag);
  viewEl.setAttribute('aria-busy', 'false');
  finishNavigation(shouldFocus);

  if (cards.length > 0) void hydrateCards(cards, token);
}

/* ---------- Detail shell ---------- */

function errorCallout(message) {
  const box = el('div', 'callout callout-error');
  box.setAttribute('role', 'alert');
  box.append(el('strong', 'callout-title', 'Could not load this section'), el('p', 'callout-text', message));
  return box;
}

function buildResultsPanel(bundle) {
  const section = el('section', 'panel');
  section.setAttribute('aria-labelledby', 'results-heading');
  const heading = el('h2', 'panel-title', 'Results');
  heading.id = 'results-heading';
  section.append(heading);

  const results = Array.isArray(bundle.results) ? bundle.results.filter(isRecord) : [];
  if (results.length === 0) {
    section.append(el('p', 'muted', 'No command results recorded.'));
    return section;
  }

  const list = el('ul', 'result-list');
  for (const result of results) {
    const item = el('li', 'result-row');
    item.append(el('span', 'result-label', isNonEmptyString(result.label) ? result.label : 'command'));
    const code = result.exit_code;
    if (typeof code === 'number' && Number.isFinite(code)) {
      item.append(badge(`exit ${code}`, code === 0 ? 'pass' : 'fail'));
    } else {
      item.append(badge('exit n/a', 'neutral'));
    }
    list.append(item);
  }
  section.append(list);
  return section;
}

function buildCommandsPanel(bundle) {
  const section = el('section', 'panel');
  section.setAttribute('aria-labelledby', 'commands-heading');
  const heading = el('h2', 'panel-title', 'Commands');
  heading.id = 'commands-heading';
  section.append(heading);

  const commands = Array.isArray(bundle.commands)
    ? bundle.commands.filter((command) => typeof command === 'string' && command.trim() !== '')
    : [];
  if (commands.length === 0) {
    section.append(el('p', 'muted', 'No commands recorded.'));
    return section;
  }

  for (const command of commands) {
    const block = el('pre', 'code-block');
    block.append(el('code', null, command));
    section.append(block);
  }
  return section;
}

function buildArtifactsPanel(bundle) {
  const section = el('section', 'panel');
  section.setAttribute('aria-labelledby', 'artifacts-heading');
  const heading = el('h2', 'panel-title', 'Artifacts');
  heading.id = 'artifacts-heading';
  section.append(heading);

  const artifacts = getArtifacts(bundle);
  if (artifacts.length === 0) {
    section.append(el('p', 'muted', 'No artifacts are listed for this bundle.'));
    return section;
  }

  const list = el('ul', 'artifact-list');
  for (const artifact of artifacts) {
    const item = el('li', 'artifact-item');
    const head = el('div', 'artifact-head');
    if (isNonEmptyString(artifact.role)) head.append(el('span', 'role-chip', artifact.role));

    const label = artifactLabel(artifact);
    const pathOk = isSafeDataPath(artifact.path);
    if (pathOk) {
      const link = el('a', 'artifact-link', label);
      link.href = artifact.path;
      link.target = '_blank';
      link.rel = 'noopener';
      link.append(el('span', 'sr-only', ' (opens in a new tab)'));
      head.append(link);
    } else {
      head.append(el('span', 'artifact-link artifact-link-disabled', label));
    }
    item.append(head);

    const meta = el('div', 'artifact-meta');
    const shaItem = el('span', 'meta-item');
    shaItem.append(el('span', 'meta-label', 'sha256 '));
    shaItem.append(el('code', null, isNonEmptyString(artifact.sha256) ? artifact.sha256 : 'not recorded'));
    const sizeItem = el('span', 'meta-item');
    sizeItem.append(el('span', 'meta-label', 'size '));
    sizeItem.append(el('code', null, formatBytes(artifact.bytes)));
    meta.append(shaItem, sizeItem);
    item.append(meta);

    if (!pathOk) {
      item.append(el('p', 'card-error', 'Invalid artifact path — expected a relative file under data/.'));
    }
    list.append(item);
  }
  section.append(list);
  return section;
}

function renderDetail(bundle, token, shouldFocus) {
  const meta = KIND_META[bundle.kind] || {
    label: isNonEmptyString(bundle.kind) ? bundle.kind : 'Unknown kind',
    heading: 'Details',
  };
  const titleText = isNonEmptyString(bundle.title) ? bundle.title : bundle.id;
  setPageTitle(`${titleText} — Proofgate`);

  const frag = document.createDocumentFragment();
  const back = el('a', 'back-link', '← All reports');
  back.href = '#/';
  frag.append(back);

  const header = el('header', 'detail-header');
  header.append(el('h1', 'detail-title', titleText));

  const metaRow = el('div', 'detail-meta');
  metaRow.append(el('span', 'kind-chip', meta.label));
  const verdictSlot = el('span', 'verdict-slot');
  verdictSlot.append(badge('CHECKING', 'neutral'));
  metaRow.append(verdictSlot);
  header.append(metaRow);

  if (isNonEmptyString(bundle.summary)) header.append(el('p', 'detail-summary', bundle.summary));
  if (isNonEmptyString(bundle.notes)) header.append(el('p', 'detail-notes', bundle.notes));
  frag.append(header);

  frag.append(buildResultsPanel(bundle));
  frag.append(buildCommandsPanel(bundle));

  const kindSection = el('section', 'panel kind-section');
  kindSection.setAttribute('aria-labelledby', 'kind-heading');
  const kindHeading = el('h2', 'panel-title', meta.heading);
  kindHeading.id = 'kind-heading';
  const kindBody = el('div', 'kind-body');
  kindBody.setAttribute('aria-busy', 'true');
  kindBody.append(el('p', 'loading-line', 'Loading artifacts…'));
  kindSection.append(kindHeading, kindBody);
  frag.append(kindSection);

  frag.append(buildArtifactsPanel(bundle));

  viewEl.replaceChildren(frag);
  viewEl.setAttribute('aria-busy', 'false');
  finishNavigation(shouldFocus);

  void hydrateDetail(bundle, token, { verdictSlot, kindBody });
}

/* ---------- Kind-specific rendering ---------- */

function setVerdict(slot, verdict) {
  slot.replaceChildren(verdictBadge(verdict));
}

async function loadArtifactSet(bundle, specs) {
  const entries = await Promise.all(specs.map(async (spec) => {
    const artifact = findArtifact(bundle, spec.role);
    if (!artifact) {
      if (spec.optional) return [spec.role, { artifact: null, value: null, error: null, skipped: true }];
      return [spec.role, { artifact: null, value: null, error: new Error(`No "${spec.role}" artifact is listed for this bundle.`), skipped: false }];
    }
    try {
      const value = spec.type === 'json' ? await fetchArtifactJson(artifact) : await fetchArtifactText(artifact);
      return [spec.role, { artifact, value, error: null, skipped: false }];
    } catch (error) {
      return [spec.role, { artifact, value: null, error, skipped: false }];
    }
  }));
  return new Map(entries);
}

function parseLoaded(entry, parser) {
  if (entry.error) return { value: null, error: entry.error };
  if (entry.skipped) return { value: null, error: null, skipped: true };
  try {
    return { value: parser(entry.value, artifactLabel(entry.artifact)), error: null };
  } catch (error) {
    return { value: null, error };
  }
}

function createTableWrap(label) {
  const wrap = el('div', 'table-wrap');
  wrap.setAttribute('role', 'region');
  wrap.setAttribute('aria-label', label);
  wrap.tabIndex = 0;
  return wrap;
}

function createTableHead(labels) {
  const thead = el('thead');
  const row = el('tr');
  for (const label of labels) {
    const th = el('th', null, label);
    th.scope = 'col';
    row.append(th);
  }
  thead.append(row);
  return thead;
}

function createSeverityBadge(severity) {
  if (SEVERITIES.includes(severity)) return el('span', `sev sev-${severity}`, severity.toUpperCase());
  if (isNonEmptyString(severity)) return el('span', 'sev sev-unknown', severity.toUpperCase());
  return el('span', 'sev sev-unknown', 'UNKNOWN');
}

function createRuleIdCell(entry) {
  const cell = el('td');
  let hasContent = false;
  if (isNonEmptyString(entry.rule)) {
    cell.append(el('code', 'rule-code', entry.rule));
    hasContent = true;
  }
  if (isNonEmptyString(entry.id)) {
    cell.append(el('span', 'id-text', entry.id));
    hasContent = true;
  }
  if (!hasContent) cell.append(el('span', 'missing', '—'));
  return cell;
}

function buildStatGrid(report) {
  const grid = el('dl', 'stat-grid');
  const files = summaryFilesScanned(report);
  const stats = [
    ['Files scanned', files === null ? '—' : formatCount(files), 'stat'],
    ['High severity', formatCount(summaryCount(report, 'high')), 'stat stat-high'],
    ['Medium severity', formatCount(summaryCount(report, 'medium')), 'stat stat-medium'],
    ['Low severity', formatCount(summaryCount(report, 'low')), 'stat stat-low'],
  ];
  for (const [label, value, className] of stats) {
    const item = el('div', className);
    item.append(el('dt', 'stat-label', label), el('dd', null, value));
    grid.append(item);
  }
  return grid;
}

function buildDigestBar(report) {
  const bar = el('div', 'digest-bar');
  const verdictItem = el('div', 'digest-item');
  verdictItem.append(el('span', 'field-label', 'Report verdict'), verdictBadge(report.verdict));
  const digestItem = el('div', 'digest-item digest-wide');
  digestItem.append(el('span', 'field-label', 'Report digest'));
  if (report.reportDigest) digestItem.append(el('code', 'hash-value', report.reportDigest));
  else digestItem.append(el('span', 'missing', 'not recorded'));
  bar.append(verdictItem, digestItem);
  return bar;
}

function buildFindingsTable(findings) {
  const wrap = createTableWrap('Scanner findings');
  const table = el('table', 'data-table findings-table');
  table.append(el('caption', 'sr-only', 'Scanner findings'));
  table.append(createTableHead(['Rule / ID', 'Severity', 'Location', 'Message']));

  const tbody = el('tbody');
  for (const finding of findings) {
    const row = el('tr');
    row.append(createRuleIdCell(finding));

    const severityCell = el('td');
    severityCell.append(createSeverityBadge(finding.severity));
    row.append(severityCell);

    const locationCell = el('td');
    const file = isNonEmptyString(finding.file) ? finding.file : '';
    const line = typeof finding.line === 'number' || typeof finding.line === 'string' ? String(finding.line).trim() : '';
    let locationText = file;
    if (file && line) locationText = `${file}:${line}`;
    else if (!file && line) locationText = `line ${line}`;
    if (locationText) locationCell.append(el('code', 'loc-code', locationText));
    else locationCell.append(el('span', 'missing', '—'));
    if (isNonEmptyString(finding.function)) {
      const fn = el('span', 'loc-fn', 'function ');
      fn.append(el('code', null, finding.function));
      locationCell.append(fn);
    }
    row.append(locationCell);

    row.append(el('td', 'cell-message', isNonEmptyString(finding.message) ? finding.message : '—'));
    tbody.append(row);
  }
  table.append(tbody);
  wrap.append(table);
  return wrap;
}

function buildScanContent(report) {
  const nodes = [buildStatGrid(report), buildDigestBar(report)];
  if (report.findings.length === 0) {
    nodes.push(el('p', 'empty-state', 'No findings — scanner passed this candidate.'));
  } else {
    nodes.push(buildFindingsTable(report.findings));
  }
  return nodes;
}

function formatSeverityCounts(value) {
  const extraKeys = Object.keys(value).filter((key) => !SEVERITIES.includes(key));
  return [...SEVERITIES, ...extraKeys]
    .map((key) => `${key} ${displayValue(value[key]) ?? '—'}`)
    .join(' · ');
}

function buildReceiptTable(receipt) {
  const fields = RECEIPT_FIELDS.map(([key, label]) => ({ key, label }));
  const known = new Set([...fields.map((field) => field.key), 'invoke_command']);
  for (const key of Object.keys(receipt)) {
    if (!known.has(key)) fields.push({ key, label: humanizeKey(key) });
  }

  const wrap = createTableWrap('Receipt fields');
  const table = el('table', 'data-table kv-table');
  table.append(el('caption', 'sr-only', 'Receipt fields'));
  table.append(createTableHead(['Field', 'Value']));

  const tbody = el('tbody');
  for (const { key, label } of fields) {
    const row = el('tr');
    const th = el('th', null, label);
    th.scope = 'row';
    const td = el('td');
    const value = receipt[key];

    if (key === 'verdict' && (value === 'pass' || value === 'fail')) {
      td.append(verdictBadge(value));
    } else if (key === 'severity_counts' && isRecord(value)) {
      td.append(el('code', 'value-code', formatSeverityCounts(value)));
    } else {
      const text = displayValue(value);
      if (text === null) td.append(el('span', 'missing', 'not recorded'));
      else td.append(el('code', 'value-code', text));
    }
    row.append(th, td);
    tbody.append(row);
  }
  table.append(tbody);
  wrap.append(table);
  return wrap;
}

function buildInvokeBlock(invokeCommand) {
  const frag = document.createDocumentFragment();
  frag.append(el('p', 'offline-note', 'Offline by default — unless the notes on this page state that the receipt was published on-chain, this is a local record. The command below shows how it could be submitted; this dashboard never runs it.'));
  frag.append(el('p', 'field-label', 'Invoke command'));
  const value = displayValue(invokeCommand);
  if (value === null) {
    frag.append(el('p', 'muted', 'No invoke command recorded.'));
  } else {
    const block = el('pre', 'code-block');
    block.append(el('code', null, value));
    frag.append(block);
  }
  return frag;
}

function buildReceiptSubsection(receipt, headingText) {
  const wrap = el('div', 'subsection');
  wrap.append(el('h3', 'subsection-title', headingText));
  wrap.append(buildReceiptTable(receipt));
  wrap.append(buildInvokeBlock(receipt.invoke_command));
  return wrap;
}

function buildVerifyLog(verify) {
  const log = el('div', 'verify-log');
  const lastIndex = verify.lines.length - 1;
  verify.lines.forEach((line, index) => {
    const trimmed = line.trim();
    let className = 'verify-line';
    if (/^MISMATCH(?::|\s|$)/.test(trimmed)) className += ' verify-bad';
    else if (/^MATCH(?:\s|$)/.test(trimmed) || /^VERIFIED(?::|$)/.test(trimmed)) className += ' verify-ok';
    if (index === lastIndex) className += ' verify-final';
    log.append(el('div', className, line));
  });
  return log;
}

function buildVerifySubsection(verify, headingText) {
  const wrap = el('div', 'subsection');
  const head = el('div', 'subsection-head');
  head.append(el('h3', 'subsection-title', headingText));
  const verified = verify.status === 'verified';
  head.append(badge(verified ? 'VERIFIED' : 'MISMATCH', verified ? 'pass' : 'fail'));
  wrap.append(head, buildVerifyLog(verify));
  return wrap;
}

function buildScanReportSubsection(report) {
  const wrap = el('div', 'subsection');
  wrap.append(el('h3', 'subsection-title', 'Scan report'));
  wrap.append(...buildScanContent(report));
  return wrap;
}

function renderScanDetail(loaded, refs) {
  const parsed = parseLoaded(loaded.get('report'), parseScanReport);
  if (parsed.error) {
    const message = errorMessage(parsed.error);
    setVerdict(refs.verdictSlot, null);
    refs.kindBody.replaceChildren(errorCallout(message));
    return [message];
  }
  setVerdict(refs.verdictSlot, parsed.value.verdict);
  refs.kindBody.replaceChildren(...buildScanContent(parsed.value));
  return [];
}

function renderAttestationDetail(loaded, refs) {
  const receipt = parseLoaded(loaded.get('receipt'), parseReceipt);
  const verifyEntry = loaded.get('verify');
  const verify = verifyEntry && !verifyEntry.skipped
    ? parseLoaded(verifyEntry, parseVerifyLog)
    : { value: null, error: null, skipped: true };
  const report = parseLoaded(loaded.get('report'), parseScanReport);

  let verdict = null;
  if (receipt.value && (verify.skipped || verify.value)) {
    const receiptPassed = receipt.value.verdict === 'pass';
    const verifyPassed = verify.skipped || verify.value.status === 'verified';
    verdict = receiptPassed && verifyPassed ? 'pass' : 'fail';
  }
  setVerdict(refs.verdictSlot, verdict);

  const errors = [];
  const nodes = [];

  if (receipt.error) {
    errors.push(errorMessage(receipt.error));
    nodes.push(errorCallout(errorMessage(receipt.error)));
  } else {
    nodes.push(buildReceiptSubsection(receipt.value.receipt, 'Receipt'));
  }

  if (verify.error) {
    errors.push(errorMessage(verify.error));
    nodes.push(errorCallout(errorMessage(verify.error)));
  } else if (verify.value) {
    nodes.push(buildVerifySubsection(verify.value, 'Verification log'));
  }

  if (report.error) {
    errors.push(errorMessage(report.error));
    nodes.push(errorCallout(errorMessage(report.error)));
  } else {
    nodes.push(buildScanReportSubsection(report.value));
  }

  refs.kindBody.replaceChildren(...nodes);
  return errors;
}

function findVerifyExitCode(bundle) {
  const results = Array.isArray(bundle.results) ? bundle.results.filter(isRecord) : [];
  const match = results.find((result) => isNonEmptyString(result.label)
    && /verify/i.test(result.label)
    && typeof result.exit_code === 'number'
    && Number.isFinite(result.exit_code));
  return match ? match.exit_code : null;
}

function buildRejectedBanner(exitCode) {
  const box = el('div', 'rejected-banner');
  const badges = el('div', 'rejected-badges');
  badges.append(badge('REJECTED', 'fail badge-lg'), badge(`exit ${exitCode}`, 'fail'));
  const text = el('div');
  text.append(
    el('p', 'rejected-title', 'Do not trust this attestation.'),
    el('p', 'rejected-copy', 'guard verify recomputed the receipt fields and at least one did not match. This receipt was rejected.'),
  );
  box.append(badges, text);
  return box;
}

function renderVerifyMismatchDetail(bundle, loaded, refs) {
  const receipt = parseLoaded(loaded.get('receipt'), parseReceipt);
  const verify = parseLoaded(loaded.get('verify'), parseVerifyLog);
  const rejected = verify.value ? verify.value.status === 'mismatch' : true;

  let verdict = null;
  if (verify.value) verdict = verify.value.status === 'mismatch' ? 'fail' : 'pass';
  setVerdict(refs.verdictSlot, verdict);

  const errors = [];
  const nodes = [];
  if (rejected) {
    const exitCode = findVerifyExitCode(bundle);
    nodes.push(buildRejectedBanner(exitCode === null ? 1 : exitCode));
  }

  if (receipt.error) {
    errors.push(errorMessage(receipt.error));
    nodes.push(errorCallout(errorMessage(receipt.error)));
  } else {
    nodes.push(buildReceiptSubsection(receipt.value.receipt, rejected ? 'Rejected receipt' : 'Receipt'));
  }

  if (verify.error) {
    errors.push(errorMessage(verify.error));
    nodes.push(errorCallout(errorMessage(verify.error)));
  } else {
    nodes.push(buildVerifySubsection(verify.value, 'Verification log'));
  }

  refs.kindBody.replaceChildren(...nodes);
  return errors;
}

function buildHashCard(label, hash) {
  const card = el('div', 'hash-card');
  card.append(el('span', 'field-label', label));
  if (hash) card.append(el('code', 'hash-value', hash));
  else card.append(el('span', 'missing', 'not recorded'));
  return card;
}

function buildDiffTable(changes) {
  const wrap = createTableWrap('Wasm interface changes');
  const table = el('table', 'data-table diff-table');
  table.append(el('caption', 'sr-only', 'Wasm interface changes'));
  table.append(createTableHead(['Rule / ID', 'Severity', 'Subject', 'Message']));

  const tbody = el('tbody');
  for (const change of changes) {
    const row = el('tr');
    row.append(createRuleIdCell(change));

    const severityCell = el('td');
    severityCell.append(createSeverityBadge(change.severity));
    row.append(severityCell);

    const subjectCell = el('td');
    if (isNonEmptyString(change.subject)) subjectCell.append(el('code', null, change.subject));
    else subjectCell.append(el('span', 'missing', '—'));
    row.append(subjectCell);

    row.append(el('td', 'cell-message', isNonEmptyString(change.message) ? change.message : '—'));
    tbody.append(row);
  }
  table.append(tbody);
  wrap.append(table);
  return wrap;
}

function renderWasmDiffDetail(loaded, refs) {
  const parsed = parseLoaded(loaded.get('diff'), parseWasmDiff);
  if (parsed.error) {
    const message = errorMessage(parsed.error);
    setVerdict(refs.verdictSlot, null);
    refs.kindBody.replaceChildren(errorCallout(message));
    return [message];
  }

  const diff = parsed.value;
  setVerdict(refs.verdictSlot, diff.verdict);

  const verdictBar = el('div', 'digest-bar');
  const verdictItem = el('div', 'digest-item');
  verdictItem.append(el('span', 'field-label', 'Interface verdict'), verdictBadge(diff.verdict));
  verdictBar.append(verdictItem);

  const hashes = el('div', 'hash-grid');
  hashes.append(
    buildHashCard('Baseline wasm SHA-256', diff.baselineSha256),
    buildHashCard('Candidate wasm SHA-256', diff.candidateSha256),
  );

  const nodes = [verdictBar, hashes];
  if (diff.changes.length === 0) nodes.push(el('p', 'empty-state', 'Interfaces are identical.'));
  else nodes.push(buildDiffTable(diff.changes));

  refs.kindBody.replaceChildren(...nodes);
  return [];
}

async function hydrateDetail(bundle, token, refs) {
  const specs = DETAIL_ARTIFACTS[bundle.kind];
  if (!specs) {
    const message = `Unsupported bundle kind "${String(bundle.kind)}".`;
    setVerdict(refs.verdictSlot, null);
    refs.kindBody.setAttribute('aria-busy', 'false');
    refs.kindBody.replaceChildren(errorCallout(message));
    return;
  }

  const loaded = await loadArtifactSet(bundle, specs);
  if (token !== routeToken) return;

  let errors = [];
  if (bundle.kind === 'scan') errors = renderScanDetail(loaded, refs);
  else if (bundle.kind === 'attestation') errors = renderAttestationDetail(loaded, refs);
  else if (bundle.kind === 'verify-mismatch') errors = renderVerifyMismatchDetail(bundle, loaded, refs);
  else errors = renderWasmDiffDetail(loaded, refs);

  refs.kindBody.setAttribute('aria-busy', 'false');
  if (errors.length > 0) showBanner(`Some artifacts could not be loaded: ${errors.join(' ')}`);
}

/* ---------- Routing and startup ---------- */

function parseRoute() {
  const raw = window.location.hash;
  if (raw === '' || raw === '#' || raw === '#/') return { name: 'home' };
  if (!raw.startsWith('#/')) return { name: 'home' };
  const encoded = raw.slice(2);
  let id;
  try {
    id = decodeURIComponent(encoded);
  } catch {
    id = encoded;
  }
  return { name: 'detail', id };
}

function renderNotFound(id, shouldFocus) {
  setPageTitle('Report not found — Proofgate');
  const box = el('div', 'notfound');
  box.append(el('p', 'eyebrow', 'Unknown report'), el('h1', 'notfound-title', 'Report not found'));
  box.append(el('p', 'notfound-text', 'No report matches this bundle id:'));
  box.append(el('code', 'notfound-code', id));
  box.append(el('p', 'notfound-text', 'It may have been removed from this build, or the link may be mistyped.'));
  const link = el('a', 'button', '← Back to all reports');
  link.href = '#/';
  box.append(link);
  viewEl.replaceChildren(box);
  viewEl.setAttribute('aria-busy', 'false');
  finishNavigation(shouldFocus);
}

function renderManifestError(error, shouldFocus) {
  const message = errorMessage(error);
  setPageTitle('Dashboard unavailable — Proofgate');
  showBanner(`Dashboard data unavailable: ${message}`);

  const box = el('div', 'error-view');
  box.append(el('h1', 'error-title', 'Dashboard data unavailable'));
  box.append(el('p', 'error-text', 'The generated manifest could not be loaded. Run scripts/build-site.py to create site/data/manifest.json, then try again.'));
  const retry = el('button', 'button', 'Retry loading');
  retry.type = 'button';
  retry.addEventListener('click', () => {
    void renderRoute(false);
  });
  box.append(retry);
  viewEl.replaceChildren(box);
  viewEl.setAttribute('aria-busy', 'false');
  finishNavigation(shouldFocus);
}

async function renderRoute(shouldFocus) {
  const token = ++routeToken;
  const route = parseRoute();
  clearBanner();

  try {
    const manifest = await loadManifest();
    if (token !== routeToken) return;
    if (route.name === 'detail') {
      const bundle = manifest.bundles.find((candidate) => candidate.id === route.id);
      if (!bundle) {
        renderNotFound(route.id, shouldFocus);
        return;
      }
      renderDetail(bundle, token, shouldFocus);
    } else {
      renderHome(manifest, token, shouldFocus);
    }
  } catch (error) {
    if (token !== routeToken) return;
    renderManifestError(error, shouldFocus);
  }
}

function handleRouteChange() {
  const shouldFocus = hasRendered;
  hasRendered = true;
  void renderRoute(shouldFocus);
}

if (skipLink) {
  skipLink.addEventListener('click', (event) => {
    event.preventDefault();
    mainEl.focus();
  });
}

window.addEventListener('hashchange', handleRouteChange);
handleRouteChange();


