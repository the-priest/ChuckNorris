"""A small game to be played on a stage, with Tk: a square that walks and jumps over what comes, a counter, a button,
and things that go wrong when asked to: a crash, a hang, a leak."""
import sys, time, tkinter as tk

W, H = 640, 360
root = tk.Tk(); root.title("Box Runner"); root.geometry(f"{W}x{H}+0+0")
c = tk.Canvas(root, width=W, height=H, bg="#f0ead8", highlightthickness=0); c.pack()
box = c.create_rectangle(100, 260, 140, 300, fill="#2060c0", outline="")
rock = c.create_rectangle(640, 270, 665, 300, fill="#101010", outline="")
score = c.create_text(60, 30, text="Score 0", font=("DejaVu Sans", 18), fill="#000")
btn = c.create_rectangle(480, 20, 600, 60, fill="#d9a441", outline=""); c.create_text(540, 40, text="Start", font=("DejaVu Sans", 16))
s = {"vy": 0.0, "y": 260.0, "x": 100.0, "run": False, "rock": 640.0, "score": 0, "hits": 0, "keys": set(), "hog": [], "leak": False}

def say(*a): print(*a, flush=True)
def down(e):
    k = e.keysym.lower()
    if k in s["keys"]: return
    s["keys"].add(k)
    if k == "space" and s["y"] >= 260: s["vy"] = -11.5; say("jump")
    if k == "c": say("ERROR: about to dereference null", ); import ctypes; ctypes.string_at(0)
    if k == "h":
        say("entering the slow part"); time.sleep(60)
    if k == "l": s["leak"] = True
    if k == "q": say("bye"); root.destroy()
def up(e): s["keys"].discard(e.keysym.lower())
def click(e):
    say(f"click {e.x},{e.y} button {e.num}")
    if 480 <= e.x <= 600 and 20 <= e.y <= 60: s["run"] = True; c.itemconfig(btn, fill="#40a040"); say("started")
def tick():
    if "d" in s["keys"] or "right" in s["keys"]: s["x"] = min(600, s["x"] + 4)
    if "a" in s["keys"] or "left" in s["keys"]: s["x"] = max(0, s["x"] - 4)
    s["vy"] += 0.6; s["y"] = min(260, s["y"] + s["vy"])
    if s["leak"]: s["hog"].append(bytes([1]) * 90000)
    if s["run"]:
        s["rock"] -= 6
        if s["rock"] < -30:
            s["rock"] = 640; s["score"] += 1; c.itemconfig(score, text=f"Score {s['score']}")
        if abs(s["rock"] - s["x"]) < 34 and s["y"] > 232:
            s["hits"] += 1; s["rock"] = 640; say(f"hit {s['hits']}")
    c.coords(box, s["x"], s["y"], s["x"] + 40, s["y"] + 40); c.coords(rock, s["rock"], 270, s["rock"] + 25, 300)
    root.after(16, tick)
root.bind("<KeyPress>", down); root.bind("<KeyRelease>", up); c.bind("<Button>", click)
root.focus_force(); say("ready"); tick(); root.mainloop()
