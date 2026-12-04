# Making this plugin's icon again

`icon.png` (32 by 32) and `icon-128.png` are made on this machine, for `task-3224`. The mark is a teal
turnstile, the symbol a proof is written with. It is a generic shape rather than Lean's own logo, so
the icon copies no trademark, and its color tells it apart from the other icons in an explorer row.

Unlike most bundled icons it is drawn rather than rendered, because the mark is two rounded bars.

## 1. Draw it

With Pillow, at 1024 by 1024, on a flat navy background:

```python
from PIL import Image, ImageDraw
image = Image.new("RGB", (1024, 1024), (16, 22, 48))
draw = ImageDraw.Draw(image)
teal = (64, 214, 196)
draw.rounded_rectangle([300, 230, 420, 794], radius=60, fill=teal)
draw.rounded_rectangle([300, 452, 760, 572], radius=60, fill=teal)
image.save("_agent_output/task-3224-lean/lean-icon-source.png")
```

## 2. Turn it into the two icons

```bash
cargo run --example plugin_icon -- _agent_output/task-3224-lean/lean-icon-source.png crates/unluminous-app/plugins/lean
```
