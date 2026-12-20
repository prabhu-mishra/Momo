"""Paints blink and talk frames onto Momo's idle picture, so they line up
exactly: half-closed eyes, closed eyes, and two open mouths.

    python3 scripts/paint_face_frames.py assets/expressions/idle.png assets/expressions

Needs numpy and ffmpeg. EYES and MX/MY are the eye and mouth positions in
idle.png (1024x1536); change them for other art.
"""
import sys, subprocess, numpy as np
W, H = 1024, 1536
src, outdir = sys.argv[1], sys.argv[2]

def load(p):
    raw = subprocess.run(["ffmpeg","-v","error","-i",p,"-f","rawvideo","-pix_fmt","rgba","-"],capture_output=True,check=True).stdout
    return np.frombuffer(raw,np.uint8).reshape(H,W,4).astype(np.float64)
def save(img,p):
    subprocess.run(["ffmpeg","-v","error","-y","-f","rawvideo","-pix_fmt","rgba","-s",f"{W}x{H}","-i","-",p],
                   input=np.clip(img,0,255).round().astype(np.uint8).tobytes(),check=True)

base = load(src)
yy, xx = np.mgrid[0:H,0:W].astype(np.float64)
SKIN = base[530, 512, :3].copy()

def harmonic(img, mask, iters=2500):
    """Fill mask with a smooth surface from the surrounding skin."""
    ys, xs = np.where(mask)
    y0,y1,x0,x1 = ys.min()-2, ys.max()+3, xs.min()-2, xs.max()+3
    sub = img[y0:y1,x0:x1,:3].copy(); m = mask[y0:y1,x0:x1]
    # dark boundary pixels (lashes, hair) would smear: use skin instead
    ring = ~m
    lum = sub.mean(axis=2)
    dark = ring & (lum < 170)
    sub[dark] = SKIN
    sub[m] = SKIN
    for _ in range(iters):
        avg = (np.roll(sub,1,0)+np.roll(sub,-1,0)+np.roll(sub,1,1)+np.roll(sub,-1,1))/4
        sub[m] = avg[m]
    out = img.copy(); out[y0:y1,x0:x1,:3][m] = sub[m]
    # keep original pixels outside the mask untouched
    return out

def ellipse(cx,cy,rx,ry):
    return ((xx-cx)/rx)**2 + ((yy-cy)/ry)**2 <= 1

def stroke(img, pts, width_fn, color, region):
    """Anti-aliased polyline with varying width."""
    x0,y0,x1,y1 = region
    sx, sy = xx[y0:y1,x0:x1], yy[y0:y1,x0:x1]
    P = np.array(pts); n = len(P)
    best = np.full(sx.shape, 1e9); bw = np.zeros(sx.shape)
    for i in range(n-1):
        a, b = P[i], P[i+1]; d = b-a; L2 = (d**2).sum()
        t = np.clip(((sx-a[0])*d[0]+(sy-a[1])*d[1])/L2,0,1)
        dist = np.hypot(sx-(a[0]+t*d[0]), sy-(a[1]+t*d[1]))
        w = width_fn((i+t)/(n-1))
        closer = dist - w/2 < best - bw/2
        best = np.where(closer, dist, best); bw = np.where(closer, w, bw)
    cov = np.clip(bw/2 - best + 0.5, 0, 1)[...,None]
    sub = img[y0:y1,x0:x1,:3]
    img[y0:y1,x0:x1,:3] = sub*(1-cov) + np.array(color)*cov
    return img

def curve(x0,x1,yfn,n=40):
    return [(x, yfn((x-x0)/(x1-x0))) for x in np.linspace(x0,x1,n)]

LASH = (62,36,32)
# (cx, cy, rx, ry, outer side: -1 left, +1 right)
EYES = [(398,513,62,60,-1), (620,505,64,60,+1)]

LUM = base[...,:3].mean(axis=2)
def eye_mask(cx,cy,rx,ry):
    """The eye, plus white or near-black eye pixels just outside it (not hair)."""
    near = ellipse(cx,cy,rx*1.18,ry*1.1)
    return ellipse(cx,cy,rx,ry) | (near & ((LUM > 215) | (LUM < 60)))

def eye_region(cx,cy,rx,ry): return (int(cx-rx-20),int(cy-ry-20),int(cx+rx+20),int(cy+ry+20))

def closed(img):
    for cx,cy,rx,ry,side in EYES:
        img = harmonic(img, eye_mask(cx,cy,rx,ry))
        y = cy + ry*0.22
        pts = curve(cx-rx*0.92, cx+rx*0.92, lambda t: y + 9*np.sin(np.pi*t))
        img = stroke(img, pts, lambda t: 2.5+5.5*np.sin(np.pi*t)**0.6, LASH, eye_region(cx,cy,rx,ry))
        # two little lashes at the outer corner
        ox = cx + side*rx*0.92
        for k,(dx,dy) in enumerate([(14,-4),(12,6)]):
            img = stroke(img, [(ox-side*4, y+1+k*2), (ox+side*dx, y+dy)], lambda t: 4-2.5*t, LASH, eye_region(cx,cy,rx,ry))
    return img

def half(img):
    skin = closed_skin = None
    for cx,cy,rx,ry,side in EYES:
        filled = harmonic(img, eye_mask(cx,cy,rx,ry))
        lid = lambda x: cy - ry*0.02 - 10*np.sin(np.pi*np.clip((x-(cx-rx))/(2*rx),0,1))
        m = eye_mask(cx,cy,rx,ry) & (yy < lid(xx))
        img[...,:3][m] = filled[...,:3][m]
        pts = curve(cx-rx*0.97, cx+rx*0.97, lambda t: lid(cx-rx*0.97+t*rx*1.94)+2)
        img = stroke(img, pts, lambda t: 4+7*np.sin(np.pi*t)**0.5, LASH, eye_region(cx,cy,rx,ry))
        ox = cx + side*rx*0.97
        img = stroke(img, [(ox-side*6, lid(ox)+2), (ox+side*13, lid(ox)-5)], lambda t: 5-3*t, LASH, eye_region(cx,cy,rx,ry))
    return img

MX, MY = 509, 590
def talk(img, w, h):
    img = harmonic(img, ellipse(MX, MY+2, 34, 14))
    top = lambda x: MY - 1 + 2*((x-MX)/w)**2
    bot = lambda x: MY - 1 + h*np.sqrt(np.clip(1-((x-MX)/w)**2,0,1))
    inside = (np.abs(xx-MX) < w) & (yy > top(xx)) & (yy < bot(xx))
    # soft edge
    region = (MX-w-6, MY-8, MX+w+6, MY+h+8)
    x0,y0,x1,y1 = region
    sub = img[y0:y1,x0:x1,:3]; ins = inside[y0:y1,x0:x1]
    sub[ins] = (128,48,54)
    tongue = ins & (yy[y0:y1,x0:x1] > MY - 1 + h*0.55) 
    sub[tongue] = (232,128,138)
    img[y0:y1,x0:x1,:3] = sub
    pts_t = curve(MX-w, MX+w, lambda t: top(MX-w+2*w*t))
    pts_b = curve(MX-w, MX+w, lambda t: bot(MX-w+2*w*t))
    img = stroke(img, pts_t, lambda t: 2.6, (88,42,38), region)
    img = stroke(img, pts_b, lambda t: 1.2+1.4*np.sin(np.pi*t), (88,42,38), region)
    return img

save(half(base.copy()), f"{outdir}/blink-half.png")
save(closed(base.copy()), f"{outdir}/blink-closed.png")
save(talk(base.copy(), 15, 9), f"{outdir}/talk-1.png")
save(talk(base.copy(), 19, 17), f"{outdir}/talk-2.png")
