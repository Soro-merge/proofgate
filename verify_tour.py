import re
s = open('docs/tour/onboarding.html', encoding='utf-8').read()
# Find all step kickers
pattern = r'<div class="kicker">\s*Step (\d+)'
matches = re.findall(pattern, s)
print('Current step numbers found:', matches)