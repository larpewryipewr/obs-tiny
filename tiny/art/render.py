"""Regenerate the two embedded banners from the pinned logo sources (Pillow + CairoSVG)."""
from pathlib import Path
import cairosvg
import tempfile
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
LOGOS = [("openai", "ChatGPT", "GPT-5"), ("codex-color", "Codex", "GPT-5-Codex"),
         ("claude-color", "Claude", "Sonnet 4.5"), ("claudecode-color", "Claude Code", "Opus 4.1")]

def font(size, bold=False):
    return ImageFont.truetype("DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf", size)

def render():
    scale = 2
    bg, white, muted = "#172321", "#eff8f3", "#acbeb5"
    im = Image.new("RGB", (580 * scale, 94 * scale), bg)
    d = ImageDraw.Draw(im)
    d.text((14*scale, 7*scale), "не вайбкод всё сам", font=font(19*scale, True), fill=white)
    d.line((14*scale, 38*scale, 566*scale, 38*scale), fill="#486057", width=scale)
    with tempfile.TemporaryDirectory() as tmp:
        for i, (name, label, model) in enumerate(LOGOS):
            svg = Path(tmp, "icon.svg")
            svg.write_text((HERE / (name + ".svg")).read_text().replace("currentColor", white).replace("1em", "24"))
            png = Path(tmp, "icon.png")
            cairosvg.svg2png(url=str(svg), write_to=str(png), output_width=60, output_height=60)
            logo = Image.open(png).convert("RGBA")
            x, y = (14 + 141*i)*scale, 51*scale
            im.paste(logo, (x, y), logo)
            d.text((x+38*scale, y-scale), label, font=font(13*scale, True), fill=white)
            d.text((x+38*scale, y+18*scale), model, font=font(11*scale), fill=muted)
    im.resize((580,94), Image.Resampling.LANCZOS).save(HERE / "banner.bmp")
    # Two short rows keep labels readable in the OBS Scenes dock.
    compact = Image.new("RGB", (258, 62), bg)
    d = ImageDraw.Draw(compact)
    for i, (_, label, model) in enumerate(LOGOS):
        x, y = 5+(i%2)*129, 4+(i//2)*29
        lx = (14+i*141)*scale
        logo = im.crop((lx, 51*scale, lx+60, 51*scale+60)).resize((22,22), Image.Resampling.LANCZOS)
        compact.paste(logo, (x,y+1))
        d.text((x+28,y-1),label,font=font(10,True),fill=white)
        d.text((x+28,y+11),model,font=font(9),fill=muted)
    compact.save(HERE / "dock.png", optimize=True)

if __name__ == "__main__":
    render()
