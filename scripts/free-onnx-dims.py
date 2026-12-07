"""Makes an ONNX model's graph inputs/outputs take any height and width: their dims 2 and 3 become symbolic
("height", "width"), and the graph's value_info (inferred intermediate shapes) is dropped. Wire format only."""
import sys

def varint(b, i):
    r = s = 0
    while True:
        x = b[i]; i += 1
        r |= (x & 0x7f) << s; s += 7
        if x < 0x80: return r, i

def enc_varint(v):
    out = bytearray()
    while True:
        x = v & 0x7f; v >>= 7
        if v: out.append(x | 0x80)
        else: out.append(x); return bytes(out)

def parse(b):
    i, fields = 0, []
    while i < len(b):
        key, i = varint(b, i)
        f, wt = key >> 3, key & 7
        if wt == 0:
            v, j = varint(b, i); fields.append((f, wt, b[i:j])); i = j
        elif wt == 2:
            n, i = varint(b, i); fields.append((f, wt, b[i:i+n])); i += n
        elif wt == 1:
            fields.append((f, wt, b[i:i+8])); i += 8
        elif wt == 5:
            fields.append((f, wt, b[i:i+4])); i += 4
        else: raise ValueError(wt)
    return fields

def build(fields):
    out = bytearray()
    for f, wt, v in fields:
        out += enc_varint(f << 3 | wt)
        if wt == 2: out += enc_varint(len(v))
        out += v
    return bytes(out)

def free_shape(shape):  # TensorShapeProto: dim=1
    fs, k = [], 0
    for f, wt, v in parse(shape):
        if f == 1:
            if k in (2, 3):
                name = b"height" if k == 2 else b"width"
                v = build([(2, 2, name)])
            k += 1
        fs.append((f, wt, v))
    return build(fs)

def path(msg, fields_path, fn):
    f0, rest = fields_path[0], fields_path[1:]
    out = []
    for f, wt, v in parse(msg):
        if f == f0 and wt == 2:
            v = fn(v) if not rest else path(v, rest, fn)
        out.append((f, wt, v))
    return build(out)

model = open(sys.argv[1], 'rb').read()
def graph_fn(g):
    g = build([(f, wt, v) for f, wt, v in parse(g) if f != 13])  # value_info gone
    for io in (11, 12):  # input, output: ValueInfo.type(2).tensor_type(1).shape(2)
        g = path(g, [io, 2, 1, 2], free_shape)
    return g
model = path(model, [7], graph_fn)
open(sys.argv[2], 'wb').write(model)
