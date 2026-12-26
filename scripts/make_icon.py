#!/usr/bin/env python3
"""Генерирует минималистичную иконку Modfetch (assets/icon.png)."""
import os
import pygame

SIZE = 256
SCALE = 4
S = SIZE * SCALE

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.makedirs(os.path.join(ROOT, "assets"), exist_ok=True)
pygame.init()
pygame.display.set_mode((1, 1), pygame.NOFRAME)

surf = pygame.Surface((S, S), pygame.SRCALPHA)
surf.fill((0, 0, 0, 0))

# Тёмный скруглённый квадрат
pygame.draw.rect(surf, (9, 9, 11), (0, 0, S, S), border_radius=int(S * 0.23))

# Стрелка загрузки + лоток
white = (250, 250, 250)
w = int(S * 0.075)
cx = S // 2

def line(p1, p2):
    pygame.draw.line(surf, white, p1, p2, w)
    r = w // 2
    pygame.draw.circle(surf, white, p1, r)
    pygame.draw.circle(surf, white, p2, r)

# Шахта стрелки
line((cx, int(S * 0.24)), (cx, int(S * 0.62)))
# Наконечник
line((int(S * 0.34), int(S * 0.46)), (cx, int(S * 0.63)))
line((int(S * 0.66), int(S * 0.46)), (cx, int(S * 0.63)))
# Лоток
tray_y = int(S * 0.78)
tray_l = int(S * 0.27)
tray_r = int(S * 0.73)
line((tray_l, int(S * 0.66)), (tray_l, tray_y))
line((tray_l, tray_y), (tray_r, tray_y))
line((tray_r, tray_y), (tray_r, int(S * 0.66)))

icon = pygame.transform.smoothscale(surf, (SIZE, SIZE))
out = os.path.join(ROOT, "assets", "icon.png")
pygame.image.save(icon, out)
print("saved", out)
pygame.quit()
