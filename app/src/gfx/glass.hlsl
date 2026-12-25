// The liquid glass material. One quad per glass shape.
// Refraction here is a screen-space approximation: the background is re-sampled
// with an offset that follows a rounded-bevel height profile. It is not ray traced.
cbuffer C : register(b0) {
    float4 rect;    // x, y, w, h in pixels
    float4 shape;   // radius, blur px, blur mip, opacity
    float4 tint;    // rgb, intensity
    float4 body;    // rgb, whole-shape alpha
    float4 tone;    // saturation, brightness, contrast, noise
    float4 border;  // rgb, opacity
    float4 edge;    // border width, highlight, inner shade, reflection
    float4 lens;    // refraction px, depth px, dispersion, has background
    float4 shadow;  // opacity, softness, spread, y offset
    float4 map;     // background uv = px * map.xy + map.zw
    float4 target;  // w, h, taps, dpi scale
    float4 blob;    // drop that melts into the shape: x, y, radius, how far it reaches
    float4 blob2;
};
Texture2D bg : register(t0);
SamplerState smp : register(s0);
struct V { float4 pos : SV_Position; float2 px : TEXCOORD0; };

V vs(uint id : SV_VertexID) {
    float pad = shadow.y * 1.5 + shadow.z + abs(shadow.w) + 2.0;
    if (blob.z > 0.0) pad += max(target.x, target.y);
    float2 k = float2(id & 1, id >> 1);
    V o;
    o.px = rect.xy - pad + k * (rect.zw + pad * 2.0);
    o.pos = float4(o.px.x / target.x * 2.0 - 1.0, 1.0 - o.px.y / target.y * 2.0, 0.0, 1.0);
    return o;
}
float sd(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    float2 m = max(q, 0.0);
    // A slightly squarer norm than a circle gives continuous-looking corners.
    // Full circles stay round; everything else gets the softer corner.
    float k = abs(b.x - b.y) < 1.0 && r > b.x - 1.0 ? 2.0 : 2.35;
    float l = pow(pow(m.x + 1e-4, k) + pow(m.y + 1e-4, k), 1.0 / k);
    return min(max(q.x, q.y), 0.0) + l - r;
}
float melt(float a, float b, float k) { float h = saturate(0.5 + 0.5 * (b - a) / k); return lerp(b, a, h) - k * h * (1.0 - h); }
// The rounded rectangle, joined smoothly with up to two drops.
float field(float2 p, float2 b, float r) {
    float d = sd(p, b, r); float2 c = rect.xy + b;
    if (blob.z > 0.0) d = melt(d, length(p + c - blob.xy) - blob.z, blob.w);
    if (blob2.z > 0.0) d = melt(d, length(p + c - blob2.xy) - blob2.z, blob2.w);
    return d;
}
float3 blurred(float2 px, float seed) {
    float2 uv = px * map.xy + map.zw;
    float n = target.z;
    if (shape.y < 0.5) return bg.SampleLevel(smp, uv, 0.0).rgb;
    float3 s = 0.0; float w = 0.0;
    [loop] for (float i = 0.5; i < n; i += 1.0) {
        float r = sqrt(i / n);
        float a = i * 2.399963 + seed;
        float k = exp(-2.0 * r * r);
        s += bg.SampleLevel(smp, uv + float2(cos(a), sin(a)) * r * shape.y * 1.6 * map.xy, shape.z).rgb * k;
        w += k;
    }
    return s / w;
}
float hash(float2 p) { return frac(sin(dot(p, float2(12.9898, 78.233))) * 43758.5453); }

float4 ps(V i) : SV_Target {
    float2 hs = rect.zw * 0.5;
    float2 p = i.px - rect.xy - hs;
    float r = min(shape.x, min(hs.x, hs.y));
    float d = field(p, hs, r);
    float cov = saturate(0.5 - d);

    float2 sp = p - float2(0.0, shadow.w);
    float sdist = field(sp, hs + shadow.z, r + shadow.z);
    float soft = max(shadow.y, 0.5);
    float sh = shadow.x * pow(saturate(0.5 - sdist / (soft * 2.6)), 1.7) ;
    if (cov <= 0.0) return float4(0, 0, 0, sh * body.a);

    // Lens band: the surface curves down towards the rim.
    float depth = min(lens.y, min(hs.x, hs.y));
    float lr = max(r, depth);
    lr = min(lr, min(hs.x, hs.y));
    float dl = field(p, hs, lr);
    float2 n = float2(field(p + float2(1, 0), hs, lr) - field(p - float2(1, 0), hs, lr), field(p + float2(0, 1), hs, lr) - field(p - float2(0, 1), hs, lr));
    n = n / max(length(n), 1e-3);
    float bend = saturate(1.0 + dl / max(depth, 1.0));
    float curve = 1.0 - sqrt(max(1.0 - bend * bend, 0.0));
    float2 off = -n * lens.x * curve;

    float seed = 0.0;
    float3 c = body.rgb;
    if (lens.w > 0.5) {
        c = blurred(i.px + off, seed);
        if (lens.z > 0.001 && bend > 0.02) {
            c.r = blurred(i.px + off * (1.0 + lens.z), seed).r;
            c.b = blurred(i.px + off * (1.0 - lens.z), seed).b;
        }
        float l = dot(c, float3(0.2126, 0.7152, 0.0722));
        c = lerp(l.xxx, c, tone.x);
        c = (c - 0.5) * tone.z + 0.5;
        c = saturate(c * tone.y);
    }
    c = lerp(c, body.rgb, shape.w);
    c = lerp(c, tint.rgb, tint.a);

    float y = (p.y + hs.y) / rect.w;
    // Broad sheen: strongest at the top edge, with a faint return near the bottom.
    float sheen = pow(saturate(1.0 - y * 1.6), 2.0) + 0.25 * pow(saturate(y * 2.0 - 1.0), 3.0);
    c += edge.w * 0.17 * sheen;

    float px1 = target.w;
    float inner = exp(d / (7.0 * px1));
    float2 L = normalize(float2(-0.55, -0.83));
    float facing = dot(n, L);
    c *= 1.0 - edge.z * 0.42 * inner * saturate(0.55 - facing * 0.45);
    c += edge.z * 0.10 * inner * saturate(facing);

    float rim = saturate(1.0 + d / (1.35 * px1));
    float glow = exp(d / (2.6 * px1));
    float spec = pow(abs(facing), 2.5);
    c += edge.y * (rim * (0.14 + 0.72 * spec) + glow * 0.16 * spec);

    float bw = edge.x;
    float bm = bw > 0.01 ? saturate(d + bw + 0.5) * border.a : 0.0;
    c = lerp(c, border.rgb, bm);
    c += (hash(floor(i.px)) - 0.5) * tone.w * 0.16;
    c = saturate(c);

    float a = cov + sh * (1.0 - cov);
    return float4(c * cov, a) * body.a;
}
