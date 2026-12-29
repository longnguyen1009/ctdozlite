#!/usr/bin/env python3
"""Generate PR avatar wall, Issue leaderboard images, and github_issues.js."""

from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import hashlib
import io
import json
import math
import os
import pathlib
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Any

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

REPO = "ctdoteam1110/ctdozlite"
API_BASE = "https://api.github.com"
ROOT = pathlib.Path(__file__).resolve().parent.parent

FONT_REGULAR_PATH = ROOT / "src" / "assets" / "fonts" / "BeVietnamPro-Regular.ttf"
FONT_SEMIBOLD_PATH = ROOT / "src" / "assets" / "fonts" / "BeVietnamPro-SemiBold.ttf"

OUT_PR_WALL = ROOT / "docs" / "assets" / "pr-contributors.png"
OUT_ISSUE_LIGHT = ROOT / "docs" / "assets" / "issue-leaderboard-light.png"
OUT_ISSUE_DARK = ROOT / "docs" / "assets" / "issue-leaderboard-dark.png"
OUT_GITHUB_ISSUES_JS = ROOT / "ctdozlite_landing" / "assets" / "github_issues.js"

BOT_LOGIN_RE = re.compile(r"(\[bot\]$|^dependabot|^github-actions|^claude$)", re.IGNORECASE)
LINK_NEXT_RE = re.compile(r'<([^>]+)>;\s*rel="next"')

FALLBACK_PALETTE = [
    (37, 99, 235),
    (14, 116, 144),
    (124, 58, 237),
    (217, 119, 6),
    (16, 149, 105),
    (219, 39, 119),
    (79, 70, 229),
    (194, 65, 12),
]

THEMES: dict[str, dict[str, Any]] = {
    "light": {
        "bg": (248, 250, 252, 255),
        "outer_border": (226, 232, 240, 255),
        "card": (255, 255, 255, 255),
        "card_border": (226, 232, 240, 255),
        "shadow": (15, 23, 42, 20),
        "badge_shadow": (15, 23, 42, 42),
        "text_primary": (15, 23, 42, 255),
        "text_secondary": (100, 116, 139, 255),
        "text_muted": (148, 163, 184, 255),
        "pill_bg": (15, 23, 42, 255),
        "pill_border": (15, 23, 42, 255),
        "pill_text": (255, 255, 255, 255),
        "heart": (251, 55, 104, 255),
        "chevron_bg": (15, 23, 42, 255),
        "chevron_border": (15, 23, 42, 255),
        "chevron_fg": (255, 255, 255, 255),
        "rank_badge_bg": (255, 255, 255, 255),
        "rank_badge_border": (226, 232, 240, 255),
        "rank_badge_text": (15, 23, 42, 255),
        "divider": (241, 245, 249, 255),
        "footer_bg": (248, 250, 252, 255),
        "silver_top": (226, 232, 240),
        "silver_bot": (148, 163, 184),
        "gold_top": (253, 224, 71),
        "gold_bot": (217, 119, 6),
        "bronze_top": (234, 154, 86),
        "bronze_bot": (161, 88, 36),
        "crown_fill": (245, 158, 11, 255),
        "crown_stroke": (180, 83, 9, 255),
        "tile_inner_border": (255, 255, 255, 255),
        "list_avatar_border": (226, 232, 240, 220),
    },
    "dark": {
        "bg": (13, 17, 23, 255),
        "outer_border": (48, 54, 61, 255),
        "card": (22, 27, 34, 255),
        "card_border": (48, 54, 61, 255),
        "shadow": (0, 0, 0, 110),
        "badge_shadow": (0, 0, 0, 140),
        "text_primary": (240, 246, 252, 255),
        "text_secondary": (139, 148, 158, 255),
        "text_muted": (110, 118, 129, 255),
        "pill_bg": (33, 38, 45, 255),
        "pill_border": (48, 54, 61, 255),
        "pill_text": (240, 246, 252, 255),
        "heart": (251, 55, 104, 255),
        "chevron_bg": (33, 38, 45, 255),
        "chevron_border": (48, 54, 61, 255),
        "chevron_fg": (240, 246, 252, 255),
        "rank_badge_bg": (240, 246, 252, 255),
        "rank_badge_border": (48, 54, 61, 255),
        "rank_badge_text": (13, 17, 23, 255),
        "divider": (33, 38, 45, 255),
        "footer_bg": (18, 23, 29, 255),
        "silver_top": (203, 213, 225),
        "silver_bot": (100, 116, 139),
        "gold_top": (251, 191, 36),
        "gold_bot": (180, 83, 9),
        "bronze_top": (217, 130, 62),
        "bronze_bot": (124, 63, 20),
        "crown_fill": (251, 191, 36, 255),
        "crown_stroke": (217, 119, 6, 255),
        "tile_inner_border": (22, 27, 34, 255),
        "list_avatar_border": (48, 54, 61, 220),
    },
}


@dataclass
class PrContributor:
    login: str
    avatar_url: str
    merged_prs: int = 0
    total_prs: int = 0
    commits: int = 0


@dataclass
class IssueContributor:
    login: str
    avatar_url: str
    total_issues: int = 0
    closed_issues: int = 0
    bug_count: int = 0
    feat_count: int = 0
    latest_issue_num: int = 0
    latest_issue_title: str = ""

    def role_tag(self) -> str:
        if self.bug_count > 0 and self.feat_count > 0:
            return "BÁO LỖI & ĐỀ XUẤT"
        if self.feat_count > self.bug_count:
            return "ĐỀ XUẤT TÍNH NĂNG"
        if self.bug_count > 0:
            return "BÁO LỖI"
        return "ĐÓNG GÓP ISSUE"


def resolve_token() -> str | None:
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if token and token.strip():
        return token.strip()
    try:
        out = subprocess.check_output(
            ["gh", "auth", "token"],
            text=True,
            stderr=subprocess.DEVNULL,
            timeout=10,
        ).strip()
        if out:
            return out
    except Exception:
        pass
    return None


def make_headers(token: str | None) -> dict[str, str]:
    headers = {
        "Accept": "application/vnd.github+json",
        "User-Agent": "ctdozlite-contributors-gen",
        "X-GitHub-Api-Version": "2022-11-28",
    }
    if token:
        headers["Authorization"] = f"Bearer {token}"
    return headers


def fetch_paginated(path: str, token: str | None) -> list[dict[str, Any]]:
    url = f"{API_BASE}{path}"
    headers = make_headers(token)
    items: list[dict[str, Any]] = []
    while url:
        req = urllib.request.Request(url, headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                data = json.loads(resp.read().decode("utf-8"))
                if not isinstance(data, list):
                    raise RuntimeError(f"Expected list from {url}, got {type(data).__name__}")
                items.extend(data)
                link = resp.headers.get("Link", "")
                match = LINK_NEXT_RE.search(link)
                url = match.group(1) if match else ""
        except urllib.error.HTTPError as exc:
            body = exc.read().decode("utf-8", errors="replace")[:400]
            hint = " (set GITHUB_TOKEN or authenticate with gh auth login)" if exc.code in (401, 403) else ""
            raise RuntimeError(f"GitHub API HTTP {exc.code} for {url}{hint}: {body}") from exc
    return items


def is_bot(user: dict[str, Any] | None) -> bool:
    if not user:
        return True
    login = (user.get("login") or "").strip()
    if not login:
        return True
    if user.get("type") == "Bot":
        return True
    return bool(BOT_LOGIN_RE.search(login))


def load_font(path: pathlib.Path, size: int) -> ImageFont.FreeTypeFont:
    if not path.is_file():
        raise FileNotFoundError(f"Required font missing: {path}")
    return ImageFont.truetype(str(path), size=size)


def truncate_text(draw: ImageDraw.ImageDraw, text: str, font: ImageFont.FreeTypeFont, max_w: int) -> str:
    if draw.textlength(text, font=font) <= max_w:
        return text
    ellipsis = "…"
    trimmed = text
    while trimmed and draw.textlength(trimmed + ellipsis, font=font) > max_w:
        trimmed = trimmed[:-1]
    return (trimmed.rstrip() + ellipsis) if trimmed else ellipsis


def make_fallback_avatar(login: str, size: int) -> Image.Image:
    digest = hashlib.sha256(login.encode("utf-8")).digest()
    bg = FALLBACK_PALETTE[digest[0] % len(FALLBACK_PALETTE)]
    img = Image.new("RGBA", (size, size), bg + (255,))
    draw = ImageDraw.Draw(img)
    clean = re.sub(r"[^A-Za-z0-9]", "", login) or login
    initials = clean[:2].upper()
    font = load_font(FONT_SEMIBOLD_PATH, max(16, int(size * 0.42)))
    bbox = draw.textbbox((0, 0), initials, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    draw.text(
        ((size - tw) / 2 - bbox[0], (size - th) / 2 - bbox[1]),
        initials,
        font=font,
        fill=(255, 255, 255, 255),
    )
    return img


def download_avatar(login: str, avatar_url: str, size: int) -> tuple[str, Image.Image]:
    if avatar_url:
        sep = "&" if "?" in avatar_url else "?"
        url = f"{avatar_url}{sep}s={size}"
        req = urllib.request.Request(url, headers={"User-Agent": "ctdozlite-contributors-gen"})
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                raw = resp.read()
            im = Image.open(io.BytesIO(raw)).convert("RGBA")
            return login, im
        except Exception as exc:
            print(f"[warn] avatar download failed for @{login}: {exc}", file=sys.stderr)
    return login, make_fallback_avatar(login, size)


def fetch_avatars(entries: list[tuple[str, str]], size: int = 160) -> dict[str, Image.Image]:
    dedup: dict[str, str] = {}
    for login, url in entries:
        if login not in dedup:
            dedup[login] = url
    result: dict[str, Image.Image] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
        futs = [pool.submit(download_avatar, login, url, size) for login, url in dedup.items()]
        for fut in concurrent.futures.as_completed(futs):
            login, im = fut.result()
            result[login] = im
    return result


def rounded_mask(size: int, radius: int, scale: int = 4) -> Image.Image:
    big = Image.new("L", (size * scale, size * scale), 0)
    draw = ImageDraw.Draw(big)
    draw.rounded_rectangle(
        [0, 0, size * scale - 1, size * scale - 1],
        radius=radius * scale,
        fill=255,
    )
    return big.resize((size, size), resample=Image.Resampling.LANCZOS)


def rounded_rect_rgba(
    width: int,
    height: int,
    radius: int,
    fill: tuple[int, int, int, int],
    outline: tuple[int, int, int, int] | None = None,
    outline_width: int = 0,
    scale: int = 4,
) -> Image.Image:
    big = Image.new("RGBA", (width * scale, height * scale), (0, 0, 0, 0))
    draw = ImageDraw.Draw(big)
    inset = (outline_width * scale) // 2 if outline and outline_width else 0
    draw.rounded_rectangle(
        [inset, inset, width * scale - 1 - inset, height * scale - 1 - inset],
        radius=max(1, radius * scale - inset),
        fill=fill,
        outline=outline if outline_width else None,
        width=outline_width * scale if outline_width else 0,
    )
    return big.resize((width, height), resample=Image.Resampling.LANCZOS)


def make_vertical_gradient(size: int, top: tuple[int, int, int], bot: tuple[int, int, int]) -> Image.Image:
    grad = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    px = grad.load()
    denom = max(1, size - 1)
    for y in range(size):
        t = y / denom
        r = int(top[0] + (bot[0] - top[0]) * t)
        g = int(top[1] + (bot[1] - top[1]) * t)
        b = int(top[2] + (bot[2] - top[2]) * t)
        for x in range(size):
            px[x, y] = (r, g, b, 255)
    return grad


def paste_rounded_avatar(
    canvas: Image.Image,
    avatar: Image.Image,
    x: int,
    y: int,
    size: int,
    radius: int,
    border_color: tuple[int, int, int, int] | None = None,
    border_width: int = 2,
) -> None:
    fitted = ImageOps.fit(avatar.convert("RGBA"), (size, size), method=Image.Resampling.LANCZOS)
    mask = rounded_mask(size, radius, scale=4)
    tile = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    tile.paste(fitted, (0, 0), mask)
    canvas.alpha_composite(tile, (x, y))
    if border_color and border_width > 0:
        ring = rounded_rect_rgba(
            size,
            size,
            radius,
            fill=(0, 0, 0, 0),
            outline=border_color,
            outline_width=border_width,
            scale=4,
        )
        canvas.alpha_composite(ring, (x, y))


def draw_drop_shadow(
    canvas: Image.Image,
    x: int,
    y: int,
    width: int,
    height: int,
    radius: int,
    color: tuple[int, int, int, int],
    blur: int,
    offset_y: int = 8,
) -> None:
    pad = blur * 3
    layer = Image.new("RGBA", (width + pad * 2, height + pad * 2), (0, 0, 0, 0))
    shape = rounded_rect_rgba(width, height, radius, fill=color, scale=2)
    layer.alpha_composite(shape, (pad, pad))
    blurred = layer.filter(ImageFilter.GaussianBlur(radius=blur))
    canvas.alpha_composite(blurred, (x - pad, y - pad + offset_y))


def render_crown(width: int, height: int, fill: tuple[int, int, int, int], stroke: tuple[int, int, int, int]) -> Image.Image:
    s = 4
    w, h = width * s, height * s
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    pts = [
        (w * 0.14, h * 0.80),
        (w * 0.08, h * 0.28),
        (w * 0.34, h * 0.54),
        (w * 0.50, h * 0.16),
        (w * 0.66, h * 0.54),
        (w * 0.92, h * 0.28),
        (w * 0.86, h * 0.80),
    ]
    draw.polygon(pts, fill=fill, outline=stroke, width=3 * s)
    draw.rounded_rectangle(
        [w * 0.13, h * 0.78, w * 0.87, h * 0.92],
        radius=4 * s,
        fill=fill,
        outline=stroke,
        width=2 * s,
    )
    for cx, cy, rr in ((0.08, 0.26, 0.065), (0.50, 0.14, 0.075), (0.92, 0.26, 0.065)):
        r_px = h * rr
        draw.ellipse(
            [w * cx - r_px, h * cy - r_px, w * cx + r_px, h * cy + r_px],
            fill=fill,
            outline=stroke,
            width=2 * s,
        )
    return img.resize((width, height), resample=Image.Resampling.LANCZOS)


def render_heart(size: int, color: tuple[int, int, int, int]) -> Image.Image:
    s = 4
    n = size * s
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    pts = []
    for i in range(90):
        t = (i / 90.0) * 2.0 * math.pi
        hx = 16.0 * (math.sin(t) ** 3)
        hy = 13.0 * math.cos(t) - 5.0 * math.cos(2 * t) - 2.0 * math.cos(3 * t) - math.cos(4 * t)
        px = n * 0.5 + (hx / 36.0) * n
        py = n * 0.46 - (hy / 36.0) * n
        pts.append((px, py))
    draw.polygon(pts, fill=color)
    return img.resize((size, size), resample=Image.Resampling.LANCZOS)


def render_chevron(size: int, color: tuple[int, int, int, int]) -> Image.Image:
    s = 4
    n = size * s
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    pts = [
        (n * 0.36, n * 0.20),
        (n * 0.66, n * 0.50),
        (n * 0.36, n * 0.80),
    ]
    draw.line(pts, fill=color, width=max(2, int(n * 0.12)), joint="curve")
    for px, py in (pts[0], pts[2]):
        r = n * 0.06
        draw.ellipse([px - r, py - r, px + r, py + r], fill=color)
    return img.resize((size, size), resample=Image.Resampling.LANCZOS)


def render_pr_wall(pr_list: list[PrContributor], avatars: dict[str, Image.Image], out_path: pathlib.Path) -> tuple[int, int]:
    count = len(pr_list)
    if count <= 60:
        cols = 12
        tile, gap, pad, rx = 128, 16, 8, 24
    elif count <= 98:
        cols = 14
        tile, gap, pad, rx = 108, 14, 8, 20
    else:
        cols = 16
        tile, gap, pad, rx = 94, 12, 8, 18

    rows = max(1, math.ceil(count / cols))
    actual_cols = min(cols, max(1, count))
    width = actual_cols * tile + (actual_cols - 1) * gap + pad * 2
    height = rows * tile + (rows - 1) * gap + pad * 2

    # Keep consistent ~1728px canvas width if a full row exists
    if count >= cols:
        width = cols * tile + (cols - 1) * gap + pad * 2
        offset_x = 0
    else:
        offset_x = 0

    canvas = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    border = (128, 138, 152, 60)

    for idx, entry in enumerate(pr_list):
        r = idx // cols
        c = idx % cols
        # Center the last incomplete row gently? Left-aligned matches GitHub contributor walls (reference image 1).
        x = offset_x + pad + c * (tile + gap)
        y = pad + r * (tile + gap)
        av = avatars.get(entry.login) or make_fallback_avatar(entry.login, 160)
        paste_rounded_avatar(canvas, av, x, y, tile, rx, border_color=border, border_width=2)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="PNG", optimize=True)
    return width, height


def draw_podium_entry(
    canvas: Image.Image,
    draw: ImageDraw.ImageDraw,
    entry: IssueContributor,
    avatar: Image.Image,
    rank: int,
    cx: int,
    tile_top: int,
    tile_size: int,
    tile_rx: int,
    theme: dict[str, Any],
) -> None:
    ring_w = 10
    if rank == 1:
        grad_top, grad_bot = theme["gold_top"], theme["gold_bot"]
    elif rank == 2:
        grad_top, grad_bot = theme["silver_top"], theme["silver_bot"]
    else:
        grad_top, grad_bot = theme["bronze_top"], theme["bronze_bot"]

    tx = cx - tile_size // 2
    ty = tile_top

    if rank == 1:
        crown = render_crown(76, 52, theme["crown_fill"], theme["crown_stroke"])
        canvas.alpha_composite(crown, (cx - 38, ty - 62))

    # Soft shadow under metallic podium tile
    draw_drop_shadow(canvas, tx, ty, tile_size, tile_size, tile_rx, theme["shadow"], blur=14, offset_y=12)

    # Metallic gradient rounded-square frame
    grad = make_vertical_gradient(tile_size, grad_top, grad_bot)
    outer_mask = rounded_mask(tile_size, tile_rx, scale=4)
    frame_tile = Image.new("RGBA", (tile_size, tile_size), (0, 0, 0, 0))
    frame_tile.paste(grad, (0, 0), outer_mask)
    canvas.alpha_composite(frame_tile, (tx, ty))

    # Inner white/dark thin cushion + real avatar
    inner_size = tile_size - ring_w * 2
    inner_rx = max(12, tile_rx - ring_w)
    inner_border = theme["tile_inner_border"]
    cushion = rounded_rect_rgba(inner_size + 4, inner_size + 4, inner_rx + 2, fill=inner_border, scale=4)
    canvas.alpha_composite(cushion, (tx + ring_w - 2, ty + ring_w - 2))
    paste_rounded_avatar(
        canvas,
        avatar,
        tx + ring_w,
        ty + ring_w,
        inner_size,
        inner_rx,
        border_color=None,
        border_width=0,
    )

    # Floating circular rank badge at bottom-right corner
    badge_size = 68
    bx = tx + tile_size - badge_size + 14
    by = ty + tile_size - badge_size + 12
    draw_drop_shadow(canvas, bx, by, badge_size, badge_size, badge_size // 2, theme["badge_shadow"], blur=10, offset_y=6)
    badge = rounded_rect_rgba(
        badge_size,
        badge_size,
        badge_size // 2,
        fill=theme["rank_badge_bg"],
        outline=theme["rank_badge_border"],
        outline_width=2,
        scale=4,
    )
    canvas.alpha_composite(badge, (bx, by))
    rank_font = load_font(FONT_SEMIBOLD_PATH, 32)
    r_txt = str(rank)
    rb = draw.textbbox((0, 0), r_txt, font=rank_font)
    draw.text(
        (bx + (badge_size - (rb[2] - rb[0])) / 2 - rb[0], by + (badge_size - (rb[3] - rb[1])) / 2 - rb[1] - 1),
        r_txt,
        font=rank_font,
        fill=theme["rank_badge_text"],
    )

    # Labels below tile
    name_font = load_font(FONT_SEMIBOLD_PATH, 30)
    sub_font = load_font(FONT_REGULAR_PATH, 20)
    pill_font = load_font(FONT_SEMIBOLD_PATH, 24)

    display_login = truncate_text(draw, f"@{entry.login}", name_font, 380)
    name_y = ty + tile_size + 36
    nw = draw.textlength(display_login, font=name_font)
    draw.text((cx - nw / 2, name_y), display_login, font=name_font, fill=theme["text_primary"])

    sub_text = f"ĐÃ ĐÓNG {entry.closed_issues}/{entry.total_issues}"
    sub_y = name_y + 44
    sw = draw.textlength(sub_text, font=sub_font)
    draw.text((cx - sw / 2, sub_y), sub_text, font=sub_font, fill=theme["text_secondary"])

    # Dark rounded pill with coral heart icon + count
    pill_text = f"{entry.total_issues} issues"
    heart_sz = 26
    heart_gap = 12
    pt_bbox = draw.textbbox((0, 0), pill_text, font=pill_font)
    pt_w = pt_bbox[2] - pt_bbox[0]
    pt_h = pt_bbox[3] - pt_bbox[1]
    pill_w = int(28 * 2 + heart_sz + heart_gap + pt_w)
    pill_h = 54
    pill_x = cx - pill_w // 2
    pill_y = sub_y + 42

    pill = rounded_rect_rgba(
        pill_w,
        pill_h,
        pill_h // 2,
        fill=theme["pill_bg"],
        outline=theme["pill_border"],
        outline_width=2,
        scale=4,
    )
    canvas.alpha_composite(pill, (pill_x, pill_y))
    heart = render_heart(heart_sz, theme["heart"])
    canvas.alpha_composite(heart, (pill_x + 28, pill_y + (pill_h - heart_sz) // 2 + 1))
    draw.text(
        (pill_x + 28 + heart_sz + heart_gap - pt_bbox[0], pill_y + (pill_h - pt_h) / 2 - pt_bbox[1] - 1),
        pill_text,
        font=pill_font,
        fill=theme["pill_text"],
    )


def render_issue_leaderboard(
    issue_list: list[IssueContributor],
    avatars: dict[str, Image.Image],
    theme_name: str,
    out_path: pathlib.Path,
) -> tuple[int, int]:
    theme = THEMES[theme_name]
    width = 1720
    top3 = issue_list[:3]
    rest = issue_list[3:10]
    remaining = max(0, len(issue_list) - 10)

    podium_height = 560
    card_x = 96
    card_w = width - card_x * 2
    row_h = 128
    footer_h = 84 if remaining > 0 else 0
    card_h = len(rest) * row_h + footer_h
    bottom_pad = 64

    total_h = podium_height + (card_h + bottom_pad if rest or remaining > 0 else 40)

    # Rounded outer frame with transparent corners
    canvas = Image.new("RGBA", (width, total_h), (0, 0, 0, 0))
    outer_bg = rounded_rect_rgba(
        width,
        total_h,
        36,
        fill=theme["bg"],
        outline=theme["outer_border"],
        outline_width=2,
        scale=2,
    )
    canvas.alpha_composite(outer_bg, (0, 0))
    draw = ImageDraw.Draw(canvas)

    # Top 3 podium (#2 left, #1 center elevated, #3 right)
    slots = [
        (1, 390, 128, 196, 44),
        (0, 860, 96, 216, 48),
        (2, 1330, 128, 196, 44),
    ]
    for idx, cx, tile_top, tile_size, tile_rx in slots:
        if idx >= len(top3):
            continue
        entry = top3[idx]
        av = avatars.get(entry.login) or make_fallback_avatar(entry.login, 160)
        draw_podium_entry(canvas, draw, entry, av, idx + 1, cx, tile_top, tile_size, tile_rx, theme)

    # Ranked List Card (#4 - #10)
    if rest or remaining > 0:
        card_y = podium_height
        draw_drop_shadow(canvas, card_x, card_y, card_w, card_h, 36, theme["shadow"], blur=18, offset_y=12)
        card_img = rounded_rect_rgba(
            card_w,
            card_h,
            36,
            fill=theme["card"],
            outline=theme["card_border"],
            outline_width=2,
            scale=2,
        )
        canvas.alpha_composite(card_img, (card_x, card_y))

        # Clip subtle footer band at bottom inside rounded card
        if footer_h > 0:
            footer_mask = rounded_mask(card_w, 36, scale=2)
            # Only round bottom corners by drawing flat top on footer overlay
            footer_strip = Image.new("RGBA", (card_w, card_h), (0, 0, 0, 0))
            fdraw = ImageDraw.Draw(footer_strip)
            fdraw.rectangle(
                [2, card_h - footer_h, card_w - 3, card_h - 3],
                fill=theme["footer_bg"],
            )
            full_card_mask = Image.new("L", (card_w, card_h), 0)
            fm_big = Image.new("L", (card_w * 2, card_h * 2), 0)
            ImageDraw.Draw(fm_big).rounded_rectangle(
                [2, 2, card_w * 2 - 3, card_h * 2 - 3],
                radius=35 * 2,
                fill=255,
            )
            full_card_mask = fm_big.resize((card_w, card_h), resample=Image.Resampling.LANCZOS)
            canvas.paste(footer_strip, (card_x, card_y), Image.composite(footer_strip.split()[3], Image.new("L", (card_w, card_h), 0), full_card_mask))
            del footer_mask

        rank_font = load_font(FONT_SEMIBOLD_PATH, 28)
        name_font = load_font(FONT_SEMIBOLD_PATH, 28)
        sub_font = load_font(FONT_REGULAR_PATH, 20)
        label_font = load_font(FONT_SEMIBOLD_PATH, 18)
        count_font = load_font(FONT_SEMIBOLD_PATH, 30)
        footer_font = load_font(FONT_REGULAR_PATH, 21)

        chevron_icon = render_chevron(28, theme["chevron_fg"])

        for i, entry in enumerate(rest):
            rank = i + 4
            ry = card_y + i * row_h
            mid_y = ry + row_h // 2

            if i > 0:
                draw.rectangle([card_x + 36, ry, card_x + card_w - 36, ry + 2], fill=theme["divider"])

            # Rank numeral centered around x=160
            r_str = str(rank)
            rb = draw.textbbox((0, 0), r_str, font=rank_font)
            draw.text(
                (160 - (rb[2] - rb[0]) / 2 - rb[0], mid_y - (rb[3] - rb[1]) / 2 - rb[1] - 1),
                r_str,
                font=rank_font,
                fill=theme["text_muted"],
            )

            # Rounded-square avatar 72x72 at x=220
            av = avatars.get(entry.login) or make_fallback_avatar(entry.login, 160)
            paste_rounded_avatar(
                canvas,
                av,
                220,
                mid_y - 36,
                72,
                16,
                border_color=theme["list_avatar_border"],
                border_width=2,
            )

            # Name & subtitle at x=320
            max_name_w = 930
            display_login = truncate_text(draw, f"@{entry.login}", name_font, max_name_w)
            draw.text((320, mid_y - 34), display_login, font=name_font, fill=theme["text_primary"])
            sub_str = f"{entry.closed_issues} ĐÃ ĐÓNG  •  {entry.role_tag()}"
            draw.text((320, mid_y + 10), sub_str, font=sub_font, fill=theme["text_secondary"])

            # Right metric column right-aligned at x=1430
            lbl = "ISSUES"
            lw = draw.textlength(lbl, font=label_font)
            draw.text((1430 - lw, mid_y - 30), lbl, font=label_font, fill=theme["text_muted"])

            cnt = str(entry.total_issues)
            cw = draw.textlength(cnt, font=count_font)
            draw.text((1430 - cw, mid_y - 2), cnt, font=count_font, fill=theme["text_primary"])

            # Far-right chevron button 64x64 at x=1480
            cb_img = rounded_rect_rgba(
                64,
                64,
                18,
                fill=theme["chevron_bg"],
                outline=theme["chevron_border"],
                outline_width=2,
                scale=4,
            )
            cb_x, cb_y = 1480, mid_y - 32
            canvas.alpha_composite(cb_img, (cb_x, cb_y))
            canvas.alpha_composite(chevron_icon, (cb_x + 18, cb_y + 18))

        if footer_h > 0:
            fy = card_y + len(rest) * row_h
            draw.rectangle([card_x + 2, fy, card_x + card_w - 3, fy + 2], fill=theme["divider"])
            footer_text = f"Và +{remaining} thành viên đóng góp khác — Xem toàn bộ tại ctdozlite.ctdo.net/contributors.html"
            fb = draw.textbbox((0, 0), footer_text, font=footer_font)
            draw.text(
                (
                    card_x + (card_w - (fb[2] - fb[0])) / 2 - fb[0],
                    fy + (footer_h - (fb[3] - fb[1])) / 2 - fb[1] - 1,
                ),
                footer_text,
                font=footer_font,
                fill=theme["text_secondary"],
            )

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="PNG", optimize=True)
    return width, total_h


def build_datasets(
    raw_pulls: list[dict[str, Any]],
    raw_issues: list[dict[str, Any]],
    raw_commits: list[dict[str, Any]],
) -> tuple[list[PrContributor], list[IssueContributor], list[dict[str, Any]], list[dict[str, Any]], list[dict[str, Any]]]:
    pr_map: dict[str, PrContributor] = {}
    js_prs: list[dict[str, Any]] = []

    for pr in raw_pulls:
        user = pr.get("user")
        merged_at = pr.get("merged_at")
        raw_state = (pr.get("state") or "open").upper()
        state = "MERGED" if merged_at else raw_state
        author_obj = {
            "login": (user or {}).get("login") or "",
            "name": "",
            "is_bot": is_bot(user),
        }
        labels = [
            {"name": lb.get("name", ""), "color": lb.get("color", "")}
            for lb in (pr.get("labels") or [])
            if isinstance(lb, dict)
        ]
        js_prs.append(
            {
                "number": pr.get("number"),
                "title": pr.get("title") or "",
                "state": state,
                "createdAt": pr.get("created_at"),
                "closedAt": pr.get("closed_at"),
                "mergedAt": merged_at,
                "labels": labels,
                "author": author_obj,
                "body": (pr.get("body") or "")[:600],
            }
        )
        if is_bot(user):
            continue
        login = user["login"]
        entry = pr_map.setdefault(
            login,
            PrContributor(login=login, avatar_url=user.get("avatar_url") or ""),
        )
        if not entry.avatar_url and user.get("avatar_url"):
            entry.avatar_url = user["avatar_url"]
        entry.total_prs += 1
        if merged_at:
            entry.merged_prs += 1

    # Remove non-bot PR authors who only have closed/unmerged PRs and 0 commits?
    # Keep union of merged_prs > 0 OR commits > 0.
    for c in raw_commits:
        if is_bot(c):
            continue
        login = c["login"]
        entry = pr_map.setdefault(
            login,
            PrContributor(login=login, avatar_url=c.get("avatar_url") or ""),
        )
        if not entry.avatar_url and c.get("avatar_url"):
            entry.avatar_url = c["avatar_url"]
        entry.commits = max(entry.commits, int(c.get("contributions") or 0))

    pr_contributors = sorted(
        [e for e in pr_map.values() if e.merged_prs > 0 or e.commits > 0],
        key=lambda e: (-e.merged_prs, -e.commits, e.login.lower()),
    )

    code_contributors = [
        {
            "login": e.login,
            "commits": e.commits,
            "mergedPrs": e.merged_prs,
        }
        for e in pr_contributors
    ]

    issue_map: dict[str, IssueContributor] = {}
    js_issues: list[dict[str, Any]] = []

    for item in raw_issues:
        if "pull_request" in item:
            continue
        user = item.get("user")
        state = (item.get("state") or "open").upper()
        labels = [
            {"name": lb.get("name", ""), "color": lb.get("color", "")}
            for lb in (item.get("labels") or [])
            if isinstance(lb, dict)
        ]
        title = item.get("title") or ""
        number = int(item.get("number") or 0)
        author_obj = {
            "login": (user or {}).get("login") or "",
            "name": "",
            "is_bot": is_bot(user),
        }
        js_issues.append(
            {
                "number": number,
                "title": title,
                "state": state,
                "createdAt": item.get("created_at"),
                "closedAt": item.get("closed_at"),
                "labels": labels,
                "author": author_obj,
                "body": (item.get("body") or "")[:600],
            }
        )
        if is_bot(user):
            continue
        login = user["login"]
        entry = issue_map.setdefault(
            login,
            IssueContributor(login=login, avatar_url=user.get("avatar_url") or ""),
        )
        if not entry.avatar_url and user.get("avatar_url"):
            entry.avatar_url = user["avatar_url"]
        entry.total_issues += 1
        if state == "CLOSED":
            entry.closed_issues += 1

        label_names = " ".join(lb["name"].lower() for lb in labels)
        t_low = title.lower()
        if "bug" in label_names or t_low.startswith(("bug", "fix")):
            entry.bug_count += 1
        if any(k in label_names for k in ("enhancement", "feature", "feat")) or t_low.startswith("feat"):
            entry.feat_count += 1
        if number > entry.latest_issue_num:
            entry.latest_issue_num = number
            entry.latest_issue_title = title

    issue_contributors = sorted(
        issue_map.values(),
        key=lambda e: (-e.total_issues, -e.closed_issues, e.login.lower()),
    )

    js_prs.sort(key=lambda x: int(x.get("number") or 0), reverse=True)
    js_issues.sort(key=lambda x: int(x.get("number") or 0), reverse=True)
    return pr_contributors, issue_contributors, code_contributors, js_issues, js_prs


def write_github_issues_js(
    js_issues: list[dict[str, Any]],
    js_prs: list[dict[str, Any]],
    code_contributors: list[dict[str, Any]],
    out_path: pathlib.Path,
) -> None:
    payload = {
        "fetchedAt": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "repo": REPO,
        "totalIssues": len(js_issues),
        "totalPrs": len(js_prs),
        "codeContributors": code_contributors,
        "issues": js_issues,
        "prs": js_prs,
    }
    out_path.parent.mkdir(parents=True, exist_ok=True)
    content = "window.CTD_GITHUB_ISSUES = " + json.dumps(payload, ensure_ascii=False, indent=2) + ";\n"
    out_path.write_text(content, encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--skip-js", action="store_true", help="Do not regenerate github_issues.js")
    args = parser.parse_args()

    # Validate bundled fonts early
    load_font(FONT_REGULAR_PATH, 20)
    load_font(FONT_SEMIBOLD_PATH, 20)

    token = resolve_token()
    print(f"Fetching GitHub data for {REPO} (auth={'yes' if token else 'no'})...")
    raw_pulls = fetch_paginated(f"/repos/{REPO}/pulls?state=all&per_page=100", token)
    raw_issues = fetch_paginated(f"/repos/{REPO}/issues?state=all&per_page=100", token)
    raw_commits = fetch_paginated(f"/repos/{REPO}/contributors?per_page=100", token)

    pr_list, issue_list, code_contributors, js_issues, js_prs = build_datasets(
        raw_pulls, raw_issues, raw_commits
    )
    print(
        f"Data summary: {len(pr_list)} PR/code contributors ({sum(x.merged_prs for x in pr_list)} merged PRs), "
        f"{len(issue_list)} issue contributors ({len(js_issues)} issues, {len(js_prs)} total PRs)"
    )

    if len(pr_list) < 20 or len(issue_list) < 50:
        print(
            f"[error] Unexpectedly low counts (pr={len(pr_list)}, issue={len(issue_list)}); aborting.",
            file=sys.stderr,
        )
        return 1

    avatar_requests: list[tuple[str, str]] = [
        *((e.login, e.avatar_url) for e in pr_list),
        *((e.login, e.avatar_url) for e in issue_list[:10]),
    ]
    print(f"Downloading {len({k for k, _ in avatar_requests})} unique avatars...")
    avatars = fetch_avatars(avatar_requests, size=160)

    pr_w, pr_h = render_pr_wall(pr_list, avatars, OUT_PR_WALL)
    print(f"Wrote {OUT_PR_WALL.relative_to(ROOT)} ({pr_w}x{pr_h}, {OUT_PR_WALL.stat().st_size:,} bytes)")

    il_w, il_h = render_issue_leaderboard(issue_list, avatars, "light", OUT_ISSUE_LIGHT)
    print(f"Wrote {OUT_ISSUE_LIGHT.relative_to(ROOT)} ({il_w}x{il_h}, {OUT_ISSUE_LIGHT.stat().st_size:,} bytes)")

    id_w, id_h = render_issue_leaderboard(issue_list, avatars, "dark", OUT_ISSUE_DARK)
    print(f"Wrote {OUT_ISSUE_DARK.relative_to(ROOT)} ({id_w}x{id_h}, {OUT_ISSUE_DARK.stat().st_size:,} bytes)")

    if not args.skip_js:
        write_github_issues_js(js_issues, js_prs, code_contributors, OUT_GITHUB_ISSUES_JS)
        print(
            f"Wrote {OUT_GITHUB_ISSUES_JS.relative_to(ROOT)} "
            f"({OUT_GITHUB_ISSUES_JS.stat().st_size:,} bytes)"
        )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
