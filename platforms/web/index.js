function pack(s) {
  const v = s.slice(1);
  if (s[0] === "s") return JSON.stringify(v);
  if (s[0] === "d") {
    const b = new DataView(new ArrayBuffer(8));
    b.setBigUint64(0, BigInt("0x" + v));
    const d = b.getFloat64(0);
    if (!Number.isFinite(d) || Object.is(d, -0))
      return JSON.stringify({ doubleBits: v });
    return Number.isInteger(d) && !String(d).includes("e")
      ? d + ".0"
      : String(d);
  }
  return v;
}
function unpack(raw) {
  if (/^-?\d+$/.test(raw)) return "i" + raw;
  const v = JSON.parse(raw);
  if (typeof v === "boolean") return "b" + raw;
  if (typeof v === "string") return "s" + v;
  if (Array.isArray(v) && v.every((x) => typeof x === "string"))
    return "l" + raw;
  if (typeof v === "number") {
    const b = new DataView(new ArrayBuffer(8));
    b.setFloat64(0, v);
    return "d" + b.getBigUint64(0).toString(16);
  }
  if (typeof v?.doubleBits === "string") return "d" + v.doubleBits;
}
export async function invoke(input) {
  const { prefix, edits } = JSON.parse(input);
  const old = new Map();
  try {
    for (const [k, v] of Object.entries(edits)) {
      old.set(k, localStorage.getItem(k));
      if (v === null) localStorage.removeItem(k);
      else localStorage.setItem(k, pack(v));
    }
  } catch (e) {
    for (const [k, v] of old)
      v === null ? localStorage.removeItem(k) : localStorage.setItem(k, v);
    throw e;
  }
  const result = Object.create(null);
  for (let i = 0; i < localStorage.length; i++) {
    const k = localStorage.key(i);
    if (k.startsWith(prefix))
      try {
        result[k] = unpack(localStorage.getItem(k));
      } catch {}
  }
  return JSON.stringify(result);
}
