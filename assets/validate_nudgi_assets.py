from pathlib import Path
from PIL import Image
root=Path('assets/nudgi')
files=sorted(root.glob('*.png'))
individual=[p for p in files if 'review' not in p.name]
assert len(individual)==22
for p in files:
    with Image.open(p) as im:
        assert im.width > 0 and im.height > 0
print(f'validated {len(individual)} individual screenshots and {len(files)-len(individual)} contact sheets')
