import Foundation

typealias Completion = @convention(c) (UInt64, UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void
enum Failure: LocalizedError {
  case message(String)
  var errorDescription: String? {
    switch self {
    case .message(let value): return value
    }
  }
}

@_cdecl("maui_preference_invoke")
func invoke(_ id: UInt64, _ input: UnsafePointer<CChar>, _ finish: @escaping Completion) {
  let data = Data(String(cString: input).utf8)
  let reply: (Any?, Error?) -> Void = { result, error in
    do {
      if let error = error { throw error }
      let encoded = try JSONSerialization.data(
        withJSONObject: result ?? NSNull(), options: [.fragmentsAllowed])
      String(decoding: encoded, as: UTF8.self).withCString { finish(id, $0, nil) }
    } catch {
      error.localizedDescription.withCString { finish(id, nil, $0) }
    }
  }
  do {
    guard let args = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
      throw Failure.message("Invalid plugin arguments")
    }
    try handle(args, reply)
  } catch { reply(nil, error) }
}

private func handle(_ r: [String: Any], _ done: @escaping (Any?, Error?) -> Void) throws {
  let name = (r["suite"] as? String) ?? (r["name"] as? String ?? "")
  guard let store = name.isEmpty ? UserDefaults.standard : UserDefaults(suiteName: name) else {
    throw Failure.message("Invalid suite")
  }
  let prefix = r["prefix"] as? String ?? ""
  for (k, value) in r["edits"] as? [String: Any] ?? [:] {
    guard let raw = value as? String else {
      store.removeObject(forKey: k)
      continue
    }
    let v = String(raw.dropFirst())
    switch raw.first {
    case "i": store.set(Int64(v), forKey: k)
    case "b": store.set(v == "true", forKey: k)
    case "s": store.set(v, forKey: k)
    case "l": store.set(try JSONDecoder().decode([String].self, from: Data(v.utf8)), forKey: k)
    case "d": store.set(Double(bitPattern: UInt64(v, radix: 16)!), forKey: k)
    default: throw Failure.message("Unknown preference type")
    }
  }
  var values: [String: String] = [:]
  for (key, item) in store.dictionaryRepresentation() where key.hasPrefix(prefix) {
    if let value = item as? String {
      values[key] = "s" + value
    } else if let value = item as? [String] {
      values[key] = "l" + String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
    } else if let v = item as? NSNumber {
      if CFGetTypeID(v) == CFBooleanGetTypeID() {
        values[key] = v.boolValue ? "btrue" : "bfalse"
      } else if "fd".contains(String(cString: v.objCType)) {
        values[key] = "d" + String(v.doubleValue.bitPattern, radix: 16)
      } else {
        values[key] = "i" + v.stringValue
      }
    }
  }
  done(values, nil)
}
