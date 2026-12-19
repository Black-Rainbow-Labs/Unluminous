# Making this plugin's icon again

`icon.png` (32 by 32) and `icon-128.png` are made on this machine, for `task-3624`. The mark is three amber rattle segments, widest at the bottom, on navy. It is a generic shape rather than any logo of Rattle or Anthropic, so the icon copies no trademark.

The mark is drawn rather than rendered, because it is a few rounded bars.

## 1. Draw it

With Pillow, at 1024 by 1024, on a flat navy background:

```python
from PIL import Image, ImageDraw
image = Image.new("RGB", (1024, 1024), (16, 22, 48))
draw = ImageDraw.Draw(image)
amber = (240, 172, 64)
draw.rounded_rectangle([392, 170, 632, 370], radius=100, fill=amber)
draw.rounded_rectangle([342, 400, 682, 610], radius=105, fill=amber)
draw.rounded_rectangle([292, 640, 732, 860], radius=110, fill=amber)
image.save("_agent_output/task-3624-rattle/rattle-icon-source.png")
```

## 2. Turn it into the two icons

```bash
cargo run --example plugin_icon -- _agent_output/task-3624-rattle/rattle-icon-source.png crates/unluminous-app/plugins/rattle
```

The crate includes `icon.png`, so a first build needs a file there to compile; any 32 by 32 PNG will do.
