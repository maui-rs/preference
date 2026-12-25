import { common } from '@kit.AbilityKit'
import { UIContext } from '@kit.ArkUI'
import { preferences } from '@kit.ArkData'
import { util } from '@kit.ArkTS'
const tag = 'rs.maui.preference:'
const notXml = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/
function encoded(wire: string): Uint8Array {
  return util.TextEncoder.create().encodeInto(tag + wire)
}
interface Request { name: string; prefix: string; edits: Record<string, string | null> }
export async function invoke(method: string, args: Object[], context: common.UIAbilityContext, ui: UIContext): Promise<Object | null> {
  const r = args[0] as Request
  const store = await preferences.getPreferences(context, {name:r.name || 'rs.maui.preference'})
  for (const k of Object.keys(r.edits)) {
    const wire = r.edits[k]
    if (wire === null) { await store.delete(k); continue }
    const v = wire.substring(1)
    switch (wire.charAt(0)) {
      case 'i': await store.put(k, BigInt(v)); break
      case 'b': await store.put(k, v === 'true'); break
      case 's': await store.put(k, notXml.test(v) ? encoded(wire) : v); break
      case 'l': {
        const list = JSON.parse(v) as string[]
        await store.put(k, list.some((item:string):boolean => notXml.test(item)) ? encoded(wire) : list)
        break
      }
      case 'd': {
        const buf = new ArrayBuffer(8)
        new DataView(buf).setBigUint64(0,BigInt('0x'+v))
        const number = new DataView(buf).getFloat64(0)
        const exact = Number.isFinite(number) && Number(number.toFixed(6)) === number && v !== '8000000000000000'
        await store.put(k,exact ? number : encoded(wire))
        break
      }
    }
  }
  if (Object.keys(r.edits).length > 0) await store.flush()
  const values = await store.getAll() as Record<string, preferences.ValueType>
  const result: Record<string,string> = {}
  for (const key of Object.keys(values)) {
    if (!key.startsWith(r.prefix)) continue
    const value = values[key]
    if (typeof value === 'string') result[key] = 's'+value
    else if (typeof value === 'bigint') result[key]='i'+value.toString()
    else if (typeof value === 'boolean') result[key]='b'+value.toString()
    else if (value instanceof Uint8Array) {
      const wire = util.TextDecoder.create('utf-8').decodeToString(value)
      if (wire.startsWith(tag)) result[key]=wire.substring(tag.length)
    }
    else if (Array.isArray(value) && value.every((v:Object):boolean=>typeof v==='string')) result[key]='l'+JSON.stringify(value)
    else if (typeof value === 'number') {
      const buf = new DataView(new ArrayBuffer(8))
      buf.setFloat64(0,value)
      result[key]='d'+buf.getBigUint64(0).toString(16)
    }
  }
  return result
}
