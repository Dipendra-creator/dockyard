#!/usr/bin/env python3
"""Generates the SVG artwork in docs/assets (banner, app preview, palette demo,
benchmark chart, architecture and engine-migration diagrams, feature icons).

Animations use plain CSS inside the SVG, which GitHub renders in READMEs.
Benchmark numbers come from docs/benchmarks.json.

    python3 scripts/gen_assets.py
"""

import json
import os
import random

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "docs", "assets")

SANS = "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'Helvetica Neue', Helvetica, Arial, sans-serif"
MONO = "'SF Mono', SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace"

# Palette (Docker Dark theme)
HEADER_A, HEADER_B = "#0a1c53", "#0d2985"
SIDEBAR, CONTENT, SURFACE = "#090b0e", "#11151a", "#1a1f26"
LINE, HEADLINE = "#313f4d", "#515151"
TEXT, MUTED, ICON = "#ffffff", "#7d93a9", "#98aaba"
GREEN, BLUE, RED, ORANGE = "#49a38d", "#4684f7", "#d55c67", "#ce7a31"

random.seed(7)


def write(name, svg):
    path = os.path.join(OUT, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(svg.strip() + "\n")
    print("wrote", os.path.relpath(path, ROOT), f"({len(svg) // 1024} KB)")


def staggered(name, i, n, prop_from, prop_to, span=.55):
    """Keyframes that hold `prop_from` until this item's turn, then ease to
    `prop_to`. No delays and no backwards fill: renderers that don't animate
    show the final state."""
    start = (i / max(n, 1)) * span * 100
    end = min(100, start + 45)
    return f"@keyframes {name}{i} {{ 0%, {start:.0f}% {{ {prop_from} }} {end:.0f}%, 100% {{ {prop_to} }} }}"


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def ship(fill="#fff", boxes_cls=("", "", "", "", "", "")):
    """The Dockyard mark on a 24x24 grid: six containers, hull and a wave."""
    xs = [(4.6, 7.4), (8.6, 7.4), (12.6, 7.4), (16.6, 7.4), (8.6, 3.4), (12.6, 3.4)]
    boxes = "".join(
        f'<rect class="{c}" x="{x}" y="{y}" width="3.4" height="3.4" rx=".5" fill="{fill}"/>'
        for (x, y), c in zip(xs, boxes_cls)
    )
    hull = f'<path d="M1.6 11.8h20.8l-3 5.6a1.6 1.6 0 0 1-1.4.8H6a1.6 1.6 0 0 1-1.4-.8z" fill="{fill}"/>'
    wave = (
        '<path d="M2 21.2c1.6 0 1.6-1.1 3.3-1.1s1.6 1.1 3.3 1.1 1.6-1.1 3.3-1.1 1.6 1.1 3.3 1.1 '
        f'1.6-1.1 3.3-1.1 1.6 1.1 3.3 1.1" fill="none" stroke="{fill}" stroke-width="1.5" stroke-linecap="round"/>'
    )
    return boxes + hull + wave


def wave_path(width, y, amp, period):
    d = f"M0 {y}"
    x = 0
    while x < width + period:
        d += f" q{period / 4} {-amp} {period / 2} 0 t{period / 2} 0"
        x += period
    return d


# ---------------------------------------------------------------------------
# Logo / app icon


def logo():
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#3b7bff"/><stop offset=".55" stop-color="#1d4fc4"/><stop offset="1" stop-color="#0a1c53"/>
    </linearGradient>
    <linearGradient id="shine" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/>
    </linearGradient>
  </defs>
  <rect x="32" y="32" width="448" height="448" rx="104" fill="url(#bg)"/>
  <rect x="32" y="32" width="448" height="448" rx="104" fill="url(#shine)"/>
  <g transform="translate(76 70) scale(15)">{ship()}</g>
</svg>"""


# ---------------------------------------------------------------------------
# Animated banner


def banner():
    W, H = 1280, 420
    waves = (
        f'<path class="wa" d="{wave_path(W + 400, 0, 9, 80)}" fill="none" stroke="#5f8dff" stroke-opacity=".35" stroke-width="3"/>'
        f'<path class="wb" d="{wave_path(W + 400, 18, 7, 120)}" fill="none" stroke="#8fb0ff" stroke-opacity=".2" stroke-width="2"/>'
    )
    drops = "\n      ".join(
        staggered("drop", i, 6, "transform: translateY(-1.4px); opacity: 0", "transform: translateY(0); opacity: 1") for i in range(6)
    )
    drop_rules = " ".join(f".d{i} {{ animation: drop{i} 1.8s cubic-bezier(.3,1.2,.5,1) }}" for i in range(6))
    chips = [("0.4 s", "to window"), ("~93 MB", "memory"), ("9 MB", "app"), ("macOS · Windows · Linux", "")]
    chip_svg, x = "", 520
    for i, (a, b) in enumerate(chips):
        label = f"{a} {b}".strip()
        w = 22 + len(label) * 9.2
        chip_svg += (
            f'<g>'
            f'<rect x="{x}" y="286" width="{w:.0f}" height="40" rx="20" fill="#ffffff" fill-opacity=".1" stroke="#ffffff" stroke-opacity=".22"/>'
            f'<text x="{x + w / 2:.0f}" y="312" text-anchor="middle" font-size="17" fill="#fff"><tspan font-weight="700">{a}</tspan>'
            f'{" " + b if b else ""}</text></g>'
        )
        x += w + 14
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{SANS}">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="{HEADER_A}"/><stop offset=".6" stop-color="{HEADER_B}"/><stop offset="1" stop-color="#1640b0"/>
    </linearGradient>
    <radialGradient id="glow" cx=".22" cy=".42" r=".55">
      <stop offset="0" stop-color="#4684f7" stop-opacity=".55"/><stop offset="1" stop-color="#4684f7" stop-opacity="0"/>
    </radialGradient>
    <pattern id="dots" width="26" height="26" patternUnits="userSpaceOnUse"><circle cx="2" cy="2" r="1.3" fill="#fff" fill-opacity=".07"/></pattern>
    <clipPath id="frame"><rect width="{W}" height="{H}" rx="28"/></clipPath>
    <style>
      @keyframes bob {{ 0%,100% {{ transform: translateY(0) rotate(0deg) }} 50% {{ transform: translateY(-7px) rotate(-1.2deg) }} }}
      @keyframes drift {{ from {{ transform: translateX(0) }} to {{ transform: translateX(-160px) }} }}
      {drops}
      .ship {{ animation: bob 5s ease-in-out infinite; transform-origin: 300px 230px }}
      .wa {{ animation: drift 7s linear infinite }}
      .wb {{ animation: drift 11s linear infinite reverse }}
      {drop_rules}
    </style>
  </defs>
  <g clip-path="url(#frame)">
    <rect width="{W}" height="{H}" fill="url(#bg)"/>
    <rect width="{W}" height="{H}" fill="url(#dots)"/>
    <rect width="{W}" height="{H}" fill="url(#glow)"/>
    <g class="ship"><g transform="translate(150 70) scale(12.5)">{ship(boxes_cls=("d0","d1","d2","d3","d4","d5"))}</g></g>
    <g transform="translate(0 352)">{waves}</g>
    <text x="520" y="178" font-size="92" font-weight="800" fill="#fff" letter-spacing="-2">Dockyard</text>
    <text x="524" y="236" font-size="28" fill="#c9d7ff">The fast, native dashboard for Docker.</text>
    {chip_svg}
  </g>
</svg>"""


# ---------------------------------------------------------------------------
# Animated app preview (generic demo data)


def sparkline_path(n=60, w=40, h=14, base=.35, jitter=.4):
    pts, v = [], base
    for i in range(n):
        v = min(1, max(.05, v + random.uniform(-jitter, jitter) * .5))
        pts.append((i * (w / 14), h - v * h))
    return "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in pts)


def preview():
    W, H = 1280, 800
    X0, Y0 = 20, 18  # window origin
    WW, WH = 1240, 762
    sb_w, hd_h, ft_h = 232, 57, 23
    cx = X0 + sb_w + 30  # content x
    rows = [
        # (indent, dot, name, id, image, ports, cpu, mem, mempct, running, extra)
        (0, "partial", "shop", "", "-", "-", "2.11%", "308.2MB / 7.65GB", "3.93%", True, "group"),
        (1, "run", "shop-web-1", "4f2a91c0d3e1", "nginx:1.27", "8080:80", "0.31%", "24.1MB / 7.65GB", "0.31%", True, ""),
        (1, "run", "shop-api-1", "9c1d2e3f4a5b", "node:22-alpine", "3000:3000", "1.62%", "188.4MB / 7.65GB", "2.40%", True, ""),
        (1, "run", "shop-db-1", "e7a8b9c0d1e2", "postgres:17", "5432:5432", "0.18%", "95.7MB / 7.65GB", "1.22%", True, ""),
        (1, "err", "shop-jobs-1", "2b3c4d5e6f70", "python:3.13-slim", "-", "0%", "0B / 0B", "0%", False, "exit 1"),
        (0, "run", "cache", "a1b2c3d4e5f6", "redis:7-alpine", "6379:6379", "0.22%", "9.8MB / 7.65GB", "0.12%", True, ""),
        (0, "stop", "docs-preview", "c0ffee12ab34", "nginx:alpine", "-", "0%", "0B / 0B", "0%", False, ""),
    ]
    side_icons = {
        "Ask Gordon": ICONS["gordon"], "Containers": BOX, "Images": '<path d="M12 2 3 7v10l9 5 9-5V7z"/><path d="M12 22V12"/><path d="m21 7-9 5-9-5"/>',
        "Volumes": '<path d="M22 12H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>',
        "Networks": ICONS["network"], "Kubernetes": '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="2.5"/><path d="M12 2v7.5M22 12h-7.5M12 14.5V22M9.5 12H2"/>',
        "Builds": '<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>',
        "Activity": ICONS["activity"], "Disk usage": ICONS["disk"], "Models": BOX,
        "MCP Toolkit": '<path d="m15 12-8.37 8.37a1 1 0 1 1-3-3L12 9"/><path d="m18 15 4-4"/><path d="M21.5 11.5 18 8l-2-2-4-1 1 4 2 2"/>',
        "Docker Hub": '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>',
        "Docker Scout": '<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="3"/>',
        "Extensions": '<path d="M9 3h6v4a2 2 0 1 0 4 0V3h0a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/>',
    }
    sidebar_items = [
        ("Ask Gordon", "BETA"), ("Containers", ""), ("Images", ""), ("Volumes", ""), ("Networks", ""),
        ("Kubernetes", ""), ("Builds", ""), ("-", ""), ("Activity", ""), ("Disk usage", ""), ("-", ""),
        ("Models", ""), ("MCP Toolkit", "BETA"), ("-", ""), ("Docker Hub", ""), ("Docker Scout", ""), ("-", ""), ("Extensions", ""),
    ]
    sb, y = "", Y0 + hd_h + 14
    for name, badge in sidebar_items:
        if name == "-":
            sb += f'<rect x="{X0 + 14}" y="{y + 6}" width="{sb_w - 28}" height="1" fill="#1c1e21"/>'
            y += 13
            continue
        if name == "Containers":
            sb += f'<rect x="{X0 + 13}" y="{y}" width="{sb_w - 27}" height="29" rx="4" fill="#313235"/>'
        sb += (
            f'<g transform="translate({X0 + 27} {y + 6}) scale(.71)" fill="none" stroke="{ICON}" stroke-width="1.9" '
            f'stroke-linecap="round" stroke-linejoin="round">{side_icons.get(name, BOX)}</g>'
        )
        sb += f'<text x="{X0 + 60}" y="{y + 20}" font-size="14.5" fill="#fff">{name}</text>'
        if badge:
            bx = X0 + 60 + len(name) * 8.1 + 8
            sb += f'<rect x="{bx:.0f}" y="{y + 7}" width="38" height="15" rx="3" fill="#0b1b4d"/><text x="{bx + 19:.0f}" y="{y + 18.5}" text-anchor="middle" font-size="10" font-weight="700" fill="#65a4f8">{badge}</text>'
        y += 29

    # Table
    cols = {"name": cx + 92, "id": cx + 252, "image": cx + 376, "ports": cx + 508, "cpu": cx + 704, "mem": cx + 722, "act": cx + 850}
    ty = Y0 + 330
    table = (
        f'<line x1="{cx}" y1="{ty + 18}" x2="{X0 + WW - 30}" y2="{ty + 18}" stroke="{HEADLINE}"/>'
        f'<rect x="{cx + 15}" y="{ty - 8}" width="15" height="15" rx="2" fill="none" stroke="#54697f"/>'
    )
    for key, label, anchor in [("name", "Name", "start"), ("id", "Container ID", "start"), ("image", "Image", "start"),
                               ("ports", "Port(s)", "start"), ("cpu", "CPU (%)", "end"), ("mem", "Memory usage", "start"),
                               ("act", "Actions", "start")]:
        table += f'<text x="{cols[key] + (10 if key == "act" else 0)}" y="{ty + 4}" font-size="14" font-weight="600" fill="#fff" text-anchor="{anchor}">{label}</text>'
    table += f'<line x1="{cols["act"]}" y1="{ty - 18}" x2="{cols["act"]}" y2="{ty + 18 + 36.5 * len(rows)}" stroke="{HEADLINE}"/>'
    for i, (ind, dot, name, cid, img, ports, cpu, mem, pct, running, extra) in enumerate(rows):
        ry = ty + 18 + 36.5 * i
        cy = ry + 18.25
        table += f'<line x1="{cx}" y1="{ry + 36.5}" x2="{X0 + WW - 30}" y2="{ry + 36.5}" stroke="{LINE}"/>'
        table += f'<rect x="{cx + 15}" y="{cy - 7.5}" width="15" height="15" rx="2" fill="none" stroke="#54697f"/>'
        if extra == "group":
            table += f'<path d="M{cx + 52} {cy - 5} l5 5 -5 5" fill="none" stroke="{BLUE}" stroke-width="2" transform="rotate(90 {cx + 54.5} {cy})"/>'
        dx = cx + 80 + (12 if ind else 0)
        if dot == "run":
            table += f'<circle class="pulse" cx="{dx}" cy="{cy}" r="5" fill="{GREEN}"/>'
        elif dot == "err":
            table += f'<circle cx="{dx}" cy="{cy}" r="5" fill="{RED}"/>'
        elif dot == "partial":
            table += f'<circle cx="{dx}" cy="{cy}" r="4.5" fill="none" stroke="{GREEN}"/><path d="M{dx} {cy - 4.5} a4.5 4.5 0 0 0 0 9z" fill="{GREEN}"/>'
        else:
            table += f'<circle cx="{dx}" cy="{cy}" r="4.5" fill="none" stroke="{MUTED}"/>'
        nx = cols["name"] + (12 if ind else 0)
        if extra == "group":
            table += f'<text x="{nx}" y="{cy + 5}" font-size="14.5" fill="#fff">{name}</text><line x1="{nx}" y1="{cy + 9}" x2="{nx + 34}" y2="{cy + 9}" stroke="#acadaf" stroke-dasharray="2 2"/>'
        else:
            table += f'<text x="{nx}" y="{cy + 5}" font-size="14.5" fill="#fff">{name}</text>'
        if extra == "exit 1":
            table += f'<rect x="{nx + 86}" y="{cy - 8.5}" width="44" height="17" rx="8.5" fill="#4a2228"/><text x="{nx + 108}" y="{cy + 3.8}" text-anchor="middle" font-size="11" font-weight="600" fill="#f0a0a8">exit 1</text>'
        table += f'<text x="{cols["id"]}" y="{cy + 5}" font-size="14" fill="#fff">{cid or "-"}</text>'
        if img != "-":
            table += f'<text x="{cols["image"]}" y="{cy + 5}" font-size="14" fill="{BLUE}" text-decoration="underline">{esc(img)}</text>'
        else:
            table += f'<text x="{cols["image"]}" y="{cy + 5}" font-size="14" fill="#fff">-</text>'
        if ports != "-":
            table += f'<text x="{cols["ports"]}" y="{cy + 5}" font-size="14" fill="{BLUE}" text-decoration="underline">{ports}</text>'
            px = cols["ports"] + len(ports) * 8.2 + 6
            table += f'<path d="M{px:.0f} {cy - 1} l6 -6 M{px + 2:.0f} {cy - 7} h4 v4" fill="none" stroke="{BLUE}" stroke-width="1.4"/>'
        else:
            table += f'<text x="{cols["ports"]}" y="{cy + 5}" font-size="14" fill="#fff">-</text>'
        if running and extra != "group":
            sx = cols["cpu"] - 92
            table += (
                f'<svg x="{sx}" y="{cy - 8}" width="40" height="16" overflow="hidden"><g class="spark" style="animation-duration:{5 + i}s">'
                f'<path d="{sparkline_path(base=.3 + .08 * i)}" fill="none" stroke="{BLUE}" stroke-width="1.3"/></g></svg>'
            )
        table += f'<text x="{cols["cpu"]}" y="{cy + 5}" font-size="14" fill="#fff" text-anchor="end">{cpu}</text>'
        table += f'<text x="{cols["mem"]}" y="{cy + 5}" font-size="14" fill="#fff">{mem}</text>'
        ax = cols["act"] + 14
        if running:
            table += f'<rect x="{ax}" y="{cy - 8}" width="16" height="16" rx="3" fill="{BLUE}"/>'
        else:
            table += f'<path d="M{ax + 3} {cy - 8} v16 l13 -8z" fill="none" stroke="{BLUE}" stroke-width="1.8" stroke-linejoin="round"/>'
        table += "".join(f'<circle cx="{ax + 40}" cy="{cy + o}" r="1.8" fill="{BLUE}"/>' for o in (-6, 0, 6))
        table += f'<line x1="{ax + 58}" y1="{cy - 10}" x2="{ax + 58}" y2="{cy + 10}" stroke="{LINE}"/>'
        tx = ax + 70
        table += (
            f'<path d="M{tx} {cy - 6} h14 M{tx + 2} {cy - 6} v11 a1.5 1.5 0 0 0 1.5 1.5 h7 a1.5 1.5 0 0 0 1.5 -1.5 v-11 '
            f'M{tx + 4.5} {cy - 6} v-2 h5 v2" fill="none" stroke="{RED}" stroke-width="1.6" stroke-linejoin="round"/>'
        )

    hdr_glyphs = [
        '<circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path d="M12 17h.01"/>',
        ICONS["alerts"],
        '<path d="M22 10 12 5 2 10l10 5 10-5z"/><path d="M6 12v5c3 3 9 3 12 0v-5"/>',
        '<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1 7 17M17 7l2.1-2.1"/>',
        "".join(f'<circle cx="{x}" cy="{y}" r="1.4" fill="#fff"/>' for x in (5, 12, 19) for y in (5, 12, 19)),
    ]
    header_icons = "".join(
        f'<g transform="translate({X0 + WW - 310 + i * 40} {Y0 + 19}) scale(.75)" fill="none" stroke="#fff" stroke-width="1.9" '
        f'stroke-linecap="round" stroke-linejoin="round">{g}</g>'
        for i, g in enumerate(hdr_glyphs)
    )
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{SANS}">
  <defs>
    <linearGradient id="hdr" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{HEADER_A}"/><stop offset="1" stop-color="{HEADER_B}"/></linearGradient>
    <clipPath id="win"><rect x="{X0}" y="{Y0}" width="{WW}" height="{WH}" rx="12"/></clipPath>
    <filter id="shadow" x="-5%" y="-5%" width="110%" height="115%"><feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="#000" flood-opacity=".35"/></filter>
    <style>
      @keyframes pulse {{ 0%,100% {{ opacity: 1 }} 50% {{ opacity: .55 }} }}
      @keyframes spark {{ from {{ transform: translateX(0) }} to {{ transform: translateX(-130px) }} }}
      @keyframes toast {{ 0%,22% {{ transform: translateY(80px); opacity: 0 }} 28%,82% {{ transform: translateY(0); opacity: 1 }} 90%,100% {{ transform: translateY(80px); opacity: 0 }} }}
      @keyframes caret {{ 0%,49% {{ opacity: 1 }} 50%,100% {{ opacity: 0 }} }}
      .pulse {{ animation: pulse 2.4s ease-in-out infinite }}
      .spark {{ animation: spark 6s linear infinite }}
      .toast {{ animation: toast 11s ease-in-out infinite }}
    </style>
  </defs>
  <g filter="url(#shadow)"><rect x="{X0}" y="{Y0}" width="{WW}" height="{WH}" rx="12" fill="{CONTENT}"/></g>
  <g clip-path="url(#win)">
    <rect x="{X0}" y="{Y0}" width="{WW}" height="{hd_h}" fill="url(#hdr)"/>
    <circle cx="{X0 + 16}" cy="{Y0 + 28.5}" r="6.5" fill="#ff5f57"/><circle cx="{X0 + 36}" cy="{Y0 + 28.5}" r="6.5" fill="#febc2e"/><circle cx="{X0 + 56}" cy="{Y0 + 28.5}" r="6.5" fill="#28c840"/>
    <g transform="translate({X0 + 80} {Y0 + 15}) scale(1.15)">{ship()}</g>
    <text x="{X0 + 113}" y="{Y0 + 36}" font-size="21" fill="#fff"><tspan font-weight="800">dock</tspan><tspan font-weight="300">yard</tspan></text>
    <rect x="{X0 + WW - 720}" y="{Y0 + 10}" width="380" height="36" rx="5" fill="#25397e"/>
    <circle cx="{X0 + WW - 698}" cy="{Y0 + 27}" r="6" fill="none" stroke="#fff" stroke-width="1.8"/><line x1="{X0 + WW - 693.5}" y1="{Y0 + 31.5}" x2="{X0 + WW - 689}" y2="{Y0 + 36}" stroke="#fff" stroke-width="1.8"/>
    <text x="{X0 + WW - 676}" y="{Y0 + 33}" font-size="15" fill="#fff">Search</text>
    <rect x="{X0 + WW - 388}" y="{Y0 + 18}" width="36" height="20" rx="3" fill="#253b86" stroke="#ffffffcc"/><text x="{X0 + WW - 370}" y="{Y0 + 32.5}" text-anchor="middle" font-size="12" font-weight="700" fill="#fff">⌘K</text>
    {header_icons}
    <rect x="{X0}" y="{Y0 + hd_h}" width="{sb_w}" height="{WH - hd_h}" fill="{SIDEBAR}"/>
    {sb}
    <text x="{cx}" y="{Y0 + 108}" font-size="19" font-weight="700" fill="#fff">Containers</text>
    <text x="{cx + 120}" y="{Y0 + 107}" font-size="13" fill="{BLUE}" text-decoration="underline">Give feedback</text>
    <circle class="pulse" cx="{X0 + WW - 196}" cy="{Y0 + 103}" r="5" fill="{GREEN}"/><text x="{X0 + WW - 186}" y="{Y0 + 108}" font-size="13" fill="{MUTED}">5 running</text>
    <circle cx="{X0 + WW - 108}" cy="{Y0 + 103}" r="4.5" fill="none" stroke="{MUTED}"/><text x="{X0 + WW - 98}" y="{Y0 + 108}" font-size="13" fill="{MUTED}">2 stopped</text>
    <text x="{cx + 14}" y="{Y0 + 158}" font-size="13" fill="#fff">Container CPU usage</text>
    <text x="{cx + 14}" y="{Y0 + 190}" font-size="18" font-weight="700"><tspan fill="{GREEN}">2.33%</tspan><tspan fill="{MUTED}"> / 1000%</tspan><tspan font-size="12" font-weight="400" fill="{MUTED}"> (10 CPUs available)</tspan></text>
    <text x="{cx + 492}" y="{Y0 + 158}" font-size="13" fill="#fff">Container memory usage</text>
    <text x="{cx + 492}" y="{Y0 + 190}" font-size="18" font-weight="700"><tspan fill="{GREEN}">317.8MB</tspan><tspan fill="{MUTED}"> / 7.65GB</tspan></text>
    <text x="{X0 + WW - 44}" y="{Y0 + 158}" font-size="13.5" fill="{BLUE}" text-anchor="end">Show charts</text>
    <rect x="{cx}" y="{Y0 + 232}" width="242" height="34" rx="4" fill="none" stroke="#484b4f"/>
    <circle cx="{cx + 20}" cy="{Y0 + 248}" r="5.5" fill="none" stroke="#fff" stroke-width="1.6"/><text x="{cx + 38}" y="{Y0 + 254}" font-size="14" fill="#888a8c">Search</text>
    <rect x="{cx + 262}" y="{Y0 + 239}" width="19" height="19" rx="3" fill="none" stroke="{BLUE}" stroke-width="1.6"/><line x1="{cx + 268.5}" y1="{Y0 + 239}" x2="{cx + 268.5}" y2="{Y0 + 258}" stroke="{BLUE}" stroke-width="1.4"/><line x1="{cx + 274.5}" y1="{Y0 + 239}" x2="{cx + 274.5}" y2="{Y0 + 258}" stroke="{BLUE}" stroke-width="1.4"/>
    <rect x="{cx + 302}" y="{Y0 + 242}" width="27" height="14" rx="7" fill="#54697f"/><circle cx="{cx + 309}" cy="{Y0 + 249}" r="9" fill="{ICON}"/>
    <text x="{cx + 342}" y="{Y0 + 254}" font-size="14.5" fill="{ICON}">Only show running containers</text>
    {table}
    <text x="{X0 + WW - 30}" y="{Y0 + WH - 44}" font-size="14" fill="#fff" text-anchor="end">Showing 7 items</text>
    <rect x="{X0}" y="{Y0 + WH - ft_h}" width="{WW}" height="{ft_h}" fill="{SIDEBAR}"/>
    <g transform="translate({X0 + 12} {Y0 + WH - ft_h + 3.5}) scale(.68)">{ship(fill=GREEN)}</g>
    <text x="{X0 + 36}" y="{Y0 + WH - 7}" font-size="12.5" fill="{GREEN}">Engine running</text>
    <text x="{X0 + 134}" y="{Y0 + WH - 7}" font-size="12.5" fill="#b0bdca">· Colima</text>
    <text x="{X0 + sb_w + 15}" y="{Y0 + WH - 7}" font-size="12.5" fill="#b0bdca">RAM 317.8 MB     CPU 0.23%     Disk: 6.41 GB used</text>
    <text x="{X0 + WW - 16}" y="{Y0 + WH - 7}" font-size="12.5" fill="{MUTED}" text-anchor="end">Engine v29.1.3</text>
    <g class="toast">
      <rect x="{X0 + sb_w + 24}" y="{Y0 + WH - 92}" width="420" height="46" rx="7" fill="#262c35" stroke="#343b45"/>
      <rect x="{X0 + sb_w + 24}" y="{Y0 + WH - 92}" width="4" height="46" rx="2" fill="{RED}"/>
      <circle cx="{X0 + sb_w + 48}" cy="{Y0 + WH - 69}" r="8" fill="none" stroke="{RED}" stroke-width="1.8"/><line x1="{X0 + sb_w + 48}" y1="{Y0 + WH - 73}" x2="{X0 + sb_w + 48}" y2="{Y0 + WH - 69}" stroke="{RED}" stroke-width="1.8"/><circle cx="{X0 + sb_w + 48}" cy="{Y0 + WH - 65.5}" r="1" fill="{RED}"/>
      <text x="{X0 + sb_w + 66}" y="{Y0 + WH - 64}" font-size="13.5" fill="#fff">shop-jobs-1 exited unexpectedly (exit code 1)</text>
    </g>
  </g>
</svg>"""


# ---------------------------------------------------------------------------
# Command palette demo


def palette():
    W, H = 960, 430
    typed = "restart api"
    cw = 10.85  # monospace advance at 18px
    results = [
        ("↻", "Restart shop-api-1", "node:22-alpine", True),
        ("↻", "Restart shop-web-1", "nginx:1.27", False),
        ("☰", "View logs of shop-api-1", "node:22-alpine", False),
        (">_", "Open shell in shop-api-1", "node:22-alpine", False),
    ]
    rows = ""
    for i, (ic, label, detail, sel) in enumerate(results):
        y = 150 + i * 44
        if sel:
            rows += f'<rect class="hl" x="196" y="{y - 26}" width="568" height="38" rx="6" fill="#2a3a55"/>'
        rows += f'<text class="r" x="218" y="{y}" font-size="15" fill="{BLUE}" font-family="{MONO}">{esc(ic)}</text>'
        rows += f'<text class="r" x="252" y="{y}" font-size="16" fill="#fff">{label}</text>'
        rows += f'<text class="r" x="744" y="{y}" font-size="13" fill="{MUTED}" text-anchor="end">{detail}</text>'
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{SANS}">
  <defs>
    <linearGradient id="hdr" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{HEADER_A}"/><stop offset="1" stop-color="{HEADER_B}"/></linearGradient>
    <clipPath id="typed"><rect class="type" x="232" y="22" width="{len(typed) * cw + 2:.0f}" height="32"/></clipPath>
    <style>
      @keyframes type {{ 0%,8% {{ width: 0 }} 40%,100% {{ width: {len(typed) * cw + 2:.0f}px }} }}
      @keyframes caretmove {{ 0%,8% {{ transform: translateX(-{len(typed) * cw:.0f}px) }} 40%,100% {{ transform: translateX(0) }} }}
      @keyframes blink {{ 0%,49% {{ opacity: 1 }} 50%,100% {{ opacity: 0 }} }}
      @keyframes show {{ 0%,40% {{ opacity: 0; transform: translateY(-6px) }} 46%,92% {{ opacity: 1; transform: translateY(0) }} 100% {{ opacity: 0 }} }}
      @keyframes press {{ 0%,74% {{ fill: #2a3a55 }} 78%,84% {{ fill: #4684f7 }} 90%,100% {{ fill: #2a3a55 }} }}
      .type {{ animation: type 6s steps({len(typed)}, end) infinite }}
      .caret {{ animation: caretmove 6s steps({len(typed)}, end) infinite }}
      .caret line {{ animation: blink 1s step-end infinite }}
      .panel, .r {{ animation: show 6s ease-out infinite }}
      .hl {{ animation: show 6s ease-out infinite, press 6s ease-out infinite }}
    </style>
  </defs>
  <rect width="{W}" height="{H}" rx="18" fill="{CONTENT}"/>
  <rect width="{W}" height="76" rx="18" fill="url(#hdr)"/><rect y="40" width="{W}" height="36" fill="url(#hdr)"/>
  <rect x="190" y="18" width="580" height="40" rx="6" fill="#25397e" stroke="#4684f7"/>
  <circle cx="211" cy="37" r="6.5" fill="none" stroke="#fff" stroke-width="2"/><line x1="216" y1="42" x2="221" y2="47" stroke="#fff" stroke-width="2"/>
  <text x="232" y="44" font-size="18" fill="#fff" font-family="{MONO}" clip-path="url(#typed)">{typed}</text>
  <g class="caret"><line x1="{233 + len(typed) * cw:.0f}" y1="27" x2="{233 + len(typed) * cw:.0f}" y2="48" stroke="#fff" stroke-width="2"/></g>
  <rect x="720" y="27" width="38" height="22" rx="4" fill="#253b86" stroke="#ffffffcc"/><text x="739" y="42.5" text-anchor="middle" font-size="12" font-weight="700" fill="#fff">⌘K</text>
  <g class="panel">
    <rect x="184" y="84" width="592" height="270" rx="10" fill="#1f242b" stroke="#343b45"/>
    <text x="206" y="112" font-size="12" font-weight="700" fill="{MUTED}" letter-spacing=".5">VERBS: START · STOP · RESTART · LOGS · EXEC · RM</text>
  </g>
  {rows}
  <g class="panel"><line x1="184" y1="322" x2="776" y2="322" stroke="#343b45"/>
  <text x="206" y="344" font-size="12.5" fill="{MUTED}">↑↓ navigate     ↵ run     esc close</text>
  <text x="756" y="344" font-size="12.5" fill="{MUTED}" text-anchor="end">try “stop all” · “logs db” · “prune images”</text></g>
  <text x="{W / 2}" y="402" text-anchor="middle" font-size="15" fill="{MUTED}">Type what you want to do — Dockyard finds the container and runs it.</text>
</svg>"""


# ---------------------------------------------------------------------------
# Benchmark chart (from docs/benchmarks.json)


def benchmark(data):
    W, H = 1100, 560
    metrics = [
        ("Start to window (cold)", data["cold_start_to_window_s"]["docker_desktop"], data["cold_start_to_window_s"]["dockyard"], "s", "{:.2f} s", "lower is better"),
        ("Dashboard app memory", data["memory_mb"]["docker_desktop_with_dashboard"]["dd_ui"], data["memory_mb"]["dockyard_with_dd_engine_no_dashboard"]["dockyard"], "MB", "{:.0f} MB", "UI processes only (RSS)"),
        ("Dashboard idle CPU", data["idle_cpu_pct"]["docker_desktop_dashboard_ui"], data["idle_cpu_pct"]["dockyard"], "%", "{:.2f} %", "lower is better"),
        ("App size on disk", data["app_size_mb"]["docker_desktop"], data["app_size_mb"]["dockyard"], "MB", "{:,.0f} MB", "lower is better"),
    ]
    rows = ""
    bar_x, bar_w = 430, 400
    for i, (label, dd, dy, unit, fmt, sub) in enumerate(metrics):
        y = 132 + i * 100
        ratio = dd / dy if dy else 0
        w_dd = bar_w
        w_dy = max(4, bar_w * dy / dd)
        rows += f'<text x="40" y="{y + 26}" font-size="19" font-weight="600" fill="#fff">{label}</text>'
        rows += f'<text x="40" y="{y + 50}" font-size="13" fill="{MUTED}">{sub}</text>'
        rows += f'<g class="b{i * 2}"><rect x="{bar_x}" y="{y + 2}" width="{w_dd:.1f}" height="26" rx="5" fill="#3a4250"/></g>'
        rows += f'<text x="{bar_x + w_dd + 12:.0f}" y="{y + 21}" font-size="15" fill="#c3c4c6">{fmt.format(dd)}</text>'
        rows += f'<text x="{bar_x - 12}" y="{y + 21}" font-size="13" fill="{MUTED}" text-anchor="end">Docker Desktop</text>'
        rows += f'<g class="b{i * 2 + 1}"><rect x="{bar_x}" y="{y + 36}" width="{w_dy:.1f}" height="26" rx="5" fill="url(#blue)"/></g>'
        rows += f'<text x="{bar_x + w_dy + 12:.0f}" y="{y + 55}" font-size="15" font-weight="700" fill="#fff">{fmt.format(dy)}</text>'
        rows += f'<text x="{bar_x - 12}" y="{y + 55}" font-size="13" fill="#9cc0ff" text-anchor="end">Dockyard</text>'
        badge = f"{ratio:.0f}× less" if ratio >= 10 else f"{ratio:.1f}× less"
        if unit == "s":
            badge = f"{ratio:.1f}× faster"
        rows += (
            f'<g class="p{i}"><rect x="{W - 170}" y="{y + 16}" width="130" height="34" rx="17" fill="#1f3d37"/>'
            f'<text x="{W - 105}" y="{y + 38}" text-anchor="middle" font-size="15" font-weight="700" fill="#6fd3b3">{badge}</text></g>'
        )
    env = data["environment"]
    kf = [staggered("grow", i, 8, "transform: scaleX(0)", "transform: scaleX(1)") for i in range(8)]
    kf += [staggered("pop", i, 4, "opacity: 0", "opacity: 1", span=.8) for i in range(4)]
    kf += [f".b{i} {{ transform-origin: {bar_x}px 0; animation: grow{i} 2.4s cubic-bezier(.2,.8,.2,1) }}" for i in range(8)]
    kf += [f".p{i} {{ animation: pop{i} 2.6s ease-out }}" for i in range(4)]
    keyframes = "\n      ".join(kf)
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{SANS}">
  <defs>
    <linearGradient id="blue" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#2f6bea"/><stop offset="1" stop-color="#5b97ff"/></linearGradient>
    <style>
      {keyframes}
    </style>
  </defs>
  <rect width="{W}" height="{H}" rx="18" fill="{CONTENT}"/>
  <text x="40" y="58" font-size="26" font-weight="800" fill="#fff">Dockyard vs Docker Desktop</text>
  <text x="40" y="88" font-size="14" fill="{MUTED}">Measured on {env["machine"]} · {env["os"]} · Docker Desktop {env["docker_desktop"]} · Dockyard {env["dockyard"]}</text>
  {rows}
  <text x="40" y="{H - 22}" font-size="12.5" fill="{MUTED}">Same engine in both runs. Keeping Docker Desktop’s engine adds its 237 MB background helper; Colima/OrbStack don’t. Data: docs/benchmarks.json</text>
</svg>"""


# ---------------------------------------------------------------------------
# Architecture diagram


def box(x, y, w, h, title, sub="", fill=SURFACE, stroke="#2c3542", title_fill="#fff", rx=10, size=16.0):
    s = f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}" stroke="{stroke}"/>'
    if sub:
        s += f'<text x="{x + w / 2}" y="{y + h / 2 - 3}" text-anchor="middle" font-size="{size}" font-weight="700" fill="{title_fill}">{esc(title)}</text>'
        s += f'<text x="{x + w / 2}" y="{y + h / 2 + 17}" text-anchor="middle" font-size="12.5" fill="{MUTED}">{esc(sub)}</text>'
    else:
        s += f'<text x="{x + w / 2}" y="{y + h / 2 + 5}" text-anchor="middle" font-size="{size}" font-weight="700" fill="{title_fill}">{esc(title)}</text>'
    return s


def architecture():
    W, H = 1200, 700
    s = ""
    # Dockyard process
    s += f'<rect x="40" y="40" width="820" height="330" rx="16" fill="#131a24" stroke="#4684f7" stroke-opacity=".6"/>'
    s += f'<g transform="translate(62 58) scale(1.2)">{ship(fill=BLUE)}</g>'
    s += f'<text x="100" y="80" font-size="20" font-weight="800" fill="#fff">Dockyard</text><text x="208" y="80" font-size="14" fill="{MUTED}">one native process · Rust + GPUI</text>'
    s += box(64, 106, 250, 84, "GPU-rendered UI", "GPUI · Metal / DirectX / Vulkan")
    s += box(332, 106, 250, 84, "Message pump", "batched updates, one render")
    s += box(600, 106, 238, 84, "Worker threads", "blocking HTTP, no async runtime")
    s += box(64, 212, 190, 70, "Interactive terminal", "alacritty_terminal", size=14)
    s += box(266, 212, 190, 70, "Engine manager", "install · start · switch", size=14)
    s += box(468, 212, 178, 70, "Data migration", "save→load · tar volumes", size=14)
    s += box(658, 212, 180, 70, "Menu bar · alerts", "status item, notifications", size=14)
    s += box(64, 300, 774, 50, "Transport: Unix socket · Windows named pipe · TCP — HTTP/1.1, chunked streams, hijacked exec", fill="#0f1620", size=13.5)
    # side services
    s += box(900, 60, 260, 84, "Claude Code CLI", "Ask Gordon (your account)")
    s += box(900, 170, 260, 84, "GitHub Releases", "update check & install")
    s += box(900, 280, 260, 84, "Docker CLI context", "optional `docker context use`")
    # engine API bar
    s += f'<rect x="40" y="430" width="1120" height="60" rx="12" fill="#0b1b4d" stroke="#4684f7"/>'
    s += f'<text x="600" y="466" text-anchor="middle" font-size="18" font-weight="700" fill="#cfe0ff">Docker Engine API — containers · images · volumes · networks · events · stats · logs · exec</text>'
    engines = [("Docker Desktop", "engine only, no dashboard"), ("Colima", "Lima VM"), ("OrbStack", "macOS"), ("Rancher Desktop", "moby"),
               ("Podman", "compatible API"), ("Native / remote", "dockerd · tcp://")]
    ew = (1120 - 5 * 16) / 6
    for i, (n, sub) in enumerate(engines):
        s += box(40 + i * (ew + 16), 560, ew, 84, n, sub, size=15)
    # animated connectors
    lines = [
        (450, 350, 450, 430), (750, 350, 750, 430),
        (860, 102, 900, 102), (860, 212, 900, 212), (860, 322, 900, 322),
    ] + [(40 + i * (ew + 16) + ew / 2, 490, 40 + i * (ew + 16) + ew / 2, 560) for i in range(6)]
    conns = "".join(f'<line class="flow" x1="{a}" y1="{b}" x2="{c}" y2="{d}" stroke="#4684f7" stroke-width="2.2" stroke-dasharray="6 6"/>' for a, b, c, d in lines)
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{SANS}">
  <defs><style>
    @keyframes flow {{ to {{ stroke-dashoffset: -24 }} }}
    .flow {{ animation: flow 1s linear infinite }}
  </style></defs>
  <rect width="{W}" height="{H}" rx="18" fill="{CONTENT}"/>
  {conns}
  {s}
</svg>"""


# ---------------------------------------------------------------------------
# Engine migration animation


def migration():
    W, H = 1200, 440
    items = [("image", "postgres:17", BLUE), ("image", "node:22-alpine", BLUE), ("volume", "db-data", ORANGE),
             ("volume", "uploads", ORANGE), ("container", "shop-api-1", GREEN), ("network", "shop_default", "#c678dd")]
    left = ""
    for i, (kind, name, color) in enumerate(items):
        y = 134 + i * 40
        left += f'<rect x="80" y="{y}" width="300" height="30" rx="6" fill="#1f2630" stroke="#2f3a48"/><rect x="80" y="{y}" width="5" height="30" rx="2" fill="{color}"/>'
        left += f'<text x="100" y="{y + 20}" font-size="14" fill="{MUTED}">{kind}</text><text x="186" y="{y + 20}" font-size="14" fill="#fff">{name}</text>'
    movers, right = "", ""
    for i, (kind, name, color) in enumerate(items):
        y = 134 + i * 40
        movers += (
            f'<g class="mv{i}"><rect x="80" y="{y}" width="300" height="30" rx="6" fill="#26324a" stroke="{color}"/>'
            f'<text x="100" y="{y + 20}" font-size="14" fill="{MUTED}">{kind}</text><text x="186" y="{y + 20}" font-size="14" fill="#fff">{name}</text></g>'
        )
        right += (
            f'<g class="ld{i}"><rect x="820" y="{y}" width="300" height="30" rx="6" fill="#1f2630" stroke="#2f3a48"/>'
            f'<rect x="820" y="{y}" width="5" height="30" rx="2" fill="{color}"/><text x="840" y="{y + 20}" font-size="14" fill="{MUTED}">{kind}</text>'
            f'<text x="926" y="{y + 20}" font-size="14" fill="#fff">{name}</text><text x="1104" y="{y + 20}" font-size="14" fill="{GREEN}" text-anchor="end">✓</text></g>'
        )
    # Each item slides across in turn, lands, and the cycle restarts. Static
    # renderers see the end state: both engines fully populated.
    n = len(items)
    kf = []
    for i in range(n):
        a = 4 + i * 11          # start moving
        b = a + 9               # arrived
        kf.append(f"@keyframes mv{i} {{ 0%, {a}% {{ transform: translateX(0); opacity: 0 }} {a + 1}% {{ opacity: 1 }} {b}% {{ transform: translateX(740px); opacity: 1 }} {b + 1}%, 100% {{ transform: translateX(740px); opacity: 0 }} }}")
        kf.append(f"@keyframes ld{i} {{ 0%, {b}% {{ opacity: 0 }} {b + 1}%, 94% {{ opacity: 1 }} 100% {{ opacity: 0 }} }}")
        kf.append(f".mv{i} {{ animation: mv{i} 10s ease-in-out infinite; opacity: 0 }} .ld{i} {{ animation: ld{i} 10s ease-out infinite }}")
    keyframes = "\n    ".join(kf)
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{SANS}">
  <defs><style>
    {keyframes}
    @keyframes flow {{ to {{ stroke-dashoffset: -24 }} }}
    .flow {{ animation: flow 1s linear infinite }}
  </style></defs>
  <rect width="{W}" height="{H}" rx="18" fill="{CONTENT}"/>
  <rect x="60" y="56" width="340" height="340" rx="14" fill="#151b24" stroke="#2c3542"/>
  <text x="80" y="90" font-size="18" font-weight="800" fill="#fff">Docker Desktop</text><text x="80" y="112" font-size="13" fill="{MUTED}">old engine · keeps its copy</text>
  <rect x="800" y="56" width="340" height="340" rx="14" fill="#151b24" stroke="#4684f7"/>
  <text x="820" y="90" font-size="18" font-weight="800" fill="#fff">Colima</text><text x="820" y="112" font-size="13" fill="{GREEN}">new engine · ready to use</text>
  {left}
  <path class="flow" d="M410 226 H790" stroke="#4684f7" stroke-width="2.5" stroke-dasharray="8 8" fill="none"/>
  <rect x="470" y="180" width="260" height="92" rx="12" fill="#0b1b4d" stroke="#4684f7"/>
  <text x="600" y="214" text-anchor="middle" font-size="17" font-weight="800" fill="#fff">Move my data here</text>
  <text x="600" y="238" text-anchor="middle" font-size="12.5" fill="#cfe0ff">images: docker save → docker load</text>
  <text x="600" y="256" text-anchor="middle" font-size="12.5" fill="#cfe0ff">volumes: tar archives, owners kept</text>
  {movers}
  {right}
  <text x="600" y="422" text-anchor="middle" font-size="14" fill="{MUTED}">Streamed engine-to-engine · nothing re-downloaded · containers recreated with the same names, ports, env and compose labels</text>
</svg>"""


# ---------------------------------------------------------------------------
# Feature icons (Lucide-style strokes on a tinted tile)

BOX = '<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>'

ICONS = {
    "fast": '<path d="M13 2 3 14h9l-1 8 10-12h-9l1-8z"/>',
    "palette": '<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>',
    "alerts": '<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>',
    "terminal": '<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>',
    "gordon": '<path d="M9.94 15.5A2 2 0 0 0 8.5 14.06l-6.14-1.58a.5.5 0 0 1 0-.96L8.5 9.94A2 2 0 0 0 9.94 8.5l1.58-6.14a.5.5 0 0 1 .96 0l1.58 6.14a2 2 0 0 0 1.44 1.44l6.14 1.58a.5.5 0 0 1 0 .96l-6.14 1.58a2 2 0 0 0-1.44 1.44l-1.58 6.14a.5.5 0 0 1-.96 0z"/>',
    "engines": '<path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/>',
    "migrate": '<path d="M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2"/><path d="M15 18H9"/><path d="M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.62l-3.48-4.35A1 1 0 0 0 17.52 8H14"/><circle cx="17" cy="18" r="2"/><circle cx="7" cy="18" r="2"/>',
    "logs": '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 13H8"/><path d="M16 17H8"/><path d="M16 13h-2"/>',
    "activity": '<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>',
    "disk": '<path d="M21 12c.55 0 1-.45.95-.99a10 10 0 0 0-8.96-8.96c-.55-.05-.99.4-.99.95v8a1 1 0 0 0 1 1z"/><path d="M21.21 15.89A10 10 0 1 1 8 2.83"/>',
    "updates": '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
    "themes": '<circle cx="13.5" cy="6.5" r=".6"/><circle cx="17.5" cy="10.5" r=".6"/><circle cx="8.5" cy="7.5" r=".6"/><circle cx="6.5" cy="12.5" r=".6"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.65-.75 1.65-1.69 0-.44-.18-.84-.44-1.13-.29-.29-.44-.65-.44-1.13a1.64 1.64 0 0 1 1.67-1.67h2c3.05 0 5.56-2.5 5.56-5.55C21.97 6.01 17.46 2 12 2z"/>',
    "menubar": '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M15 6h.01"/><path d="M18 6h.01"/>',
    "overview": '<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>',
    "network": '<rect x="16" y="16" width="6" height="6" rx="1"/><rect x="2" y="16" width="6" height="6" rx="1"/><rect x="9" y="2" width="6" height="6" rx="1"/><path d="M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3"/><path d="M12 12V8"/>',
}


def icon(body):
    return f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48">
  <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1d3a7a"/><stop offset="1" stop-color="#0d1f4d"/></linearGradient></defs>
  <rect width="48" height="48" rx="12" fill="url(#g)"/>
  <g transform="translate(12 12)" fill="none" stroke="#8fb5ff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</g>
</svg>"""


def main():
    data = json.load(open(os.path.join(ROOT, "docs", "benchmarks.json")))
    write("logo.svg", logo())
    write("banner.svg", banner())
    write("preview.svg", preview())
    write("palette.svg", palette())
    write("benchmark.svg", benchmark(data))
    write("architecture.svg", architecture())
    write("engine-migration.svg", migration())
    for name, body in ICONS.items():
        write(f"icons/{name}.svg", icon(body))


if __name__ == "__main__":
    main()
