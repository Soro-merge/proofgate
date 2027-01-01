import subprocess
import json

# Navigate to the DoraHacks build edit page
browse_exe = r'C:\Users\Devine\.local\bin\browse.exe'

# Navigate to the edit page
result = subprocess.run([browse_exe, 'navigate', 'https://dorahacks.io/build/55387/edit'], capture_output=True, text=True, timeout=10)
print('Navigate stdout:', result.stdout)
print('Navigate stderr:', result.stderr)
print('Navigate returncode:', result.returncode)