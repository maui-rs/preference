export function invoke(r: {
  edits: Record<string, string | null>;
  prefix: string;
}): Record<string, string> {
  for (const [key, value] of Object.entries(r.edits)) {
    if (value === null) wx.removeStorageSync(key);
    else wx.setStorageSync(key, value);
  }
  const values: Record<string, string> = Object.create(null);
  for (const key of wx.getStorageInfoSync().keys) {
    if (key.startsWith(r.prefix)) values[key] = wx.getStorageSync(key);
  }
  return values;
}
