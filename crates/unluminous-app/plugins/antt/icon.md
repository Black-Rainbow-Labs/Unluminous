# Making this plugin's icon again

`icon.png` (32 by 32) and `icon-128.png` are made on this machine, for `task-3624`. The mark is a violet
`λ`, the letter AnTT writes a function with, on navy. It is a generic letter rather than any logo, so the
icon copies no trademark. A first try, the equivalence sign `≡`, read as a menu button at 32 by 32.

## 1. Draw it

With Pillow and Segoe UI Bold, at 1024 by 1024, on a flat navy background:

```python
from PIL import Image, ImageDraw, ImageFont
image = Image.new("RGB", (1024, 1024), (16, 22, 48))
draw = ImageDraw.Draw(image)
font = ImageFont.truetype("C:/Windows/Fonts/segoeuib.ttf", 900)
draw.text((512, 512), "\u03bb", font=font, fill=(176, 132, 250), anchor="mm")
image.save("_agent_output/task-3624-rattle/antt-icon-source.png")
```

## 2. Turn it into the two icons

```bash
cargo run --example plugin_icon -- _agent_output/task-3624-rattle/antt-icon-source.png crates/unluminous-app/plugins/antt
```

The crate includes `icon.png`, so a first build needs a file there to compile; any 32 by 32 PNG will do.
