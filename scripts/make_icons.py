"""Draws the original app icon (a glass drop over a dock line) at every size."""
import cairocffi as cairo, io, math, struct, sys
def draw(s, grey):
    f = cairo.ImageSurface(cairo.FORMAT_ARGB32, s, s); c = cairo.Context(f); c.scale(s/64, s/64)
    def rr(x,y,w,h,r):
        c.new_path(); c.arc(x+w-r,y+r,r,-math.pi/2,0); c.arc(x+w-r,y+h-r,r,0,math.pi/2); c.arc(x+r,y+h-r,r,math.pi/2,math.pi); c.arc(x+r,y+r,r,math.pi,1.5*math.pi); c.close_path()
    g = cairo.LinearGradient(8,2,56,62)
    cols = [(0,.62,.66,.72),(1,.30,.34,.40)] if grey else [(0,.36,.83,.98),(.5,.29,.46,.98),(1,.60,.30,.93)]
    for o,r,gg,b in cols: g.add_color_stop_rgb(o,r,gg,b)
    rr(3,3,58,58,17); c.set_source(g); c.fill()
    # drop
    c.new_path(); c.move_to(32,10); c.curve_to(39,20,45,25,45,33); c.arc(32,33,13,0,math.pi); c.curve_to(19,25,25,20,32,10); c.close_path()
    w = cairo.LinearGradient(20,12,44,46); w.add_color_stop_rgba(0,1,1,1,.95); w.add_color_stop_rgba(1,1,1,1,.45); c.set_source(w); c.fill()
    # dock line
    rr(14,50.5,36,5,2.5); c.set_source_rgba(1,1,1,.92); c.fill()
    if s >= 32:
        c.new_path(); c.arc(32,33,8.6,.25*math.pi,.72*math.pi); c.set_line_width(2.4); c.set_line_cap(cairo.LINE_CAP_ROUND); c.set_source_rgba(1,1,1,.95); c.stroke()
        rr(3.8,3.8,56.4,56.4,16.2); c.set_line_width(1.4); h=cairo.LinearGradient(0,3,0,61); h.add_color_stop_rgba(0,1,1,1,.65); h.add_color_stop_rgba(.5,1,1,1,.05); h.add_color_stop_rgba(1,1,1,1,.28); c.set_source(h); c.stroke()
    b = io.BytesIO(); f.write_to_png(b); return b.getvalue()
def ico(path, grey):
    sizes=[16,20,24,32,40,48,64,256]; d=[draw(s,grey) for s in sizes]; off=6+16*len(d); h=struct.pack('<HHH',0,1,len(d))
    for s,p in zip(sizes,d): h+=struct.pack('<BBBBHHII',s%256,s%256,0,0,1,32,len(p),off); off+=len(p)
    open(path,'wb').write(h+b''.join(d))
ico('app/res/app.ico',False); ico('app/res/tray-paused.ico',True)
if len(sys.argv)>1: open(sys.argv[1],'wb').write(draw(256,False))
