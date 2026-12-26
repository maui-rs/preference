package rs.maui.preference

import android.app.Activity
import android.content.*
import androidx.datastore.preferences.core.*
import androidx.datastore.preferences.preferencesDataStoreFile
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.first
import org.json.*
import rs.maui.generated.MauiPluginHost

object PlatformPlugin {
    fun attach() {
        MauiPluginHost.register("preference") { activity, _, args, finish ->
            invoke(activity, args.getJSONObject(0), finish)
        }
    }

    fun detach() {}

    private val stores = mutableMapOf<String, androidx.datastore.core.DataStore<Preferences>>()
    private val io = CoroutineScope(SupervisorJob() + Dispatchers.IO.limitedParallelism(1))
    private const val mark = "__maui_pref:"

    private fun encode(v: Any?): String? =
        when (v) {
            is String -> if (v.startsWith(mark)) v.substring(mark.length) else "s$v"
            is Boolean -> "b$v"
            is Long,
            is Int -> "i$v"
            is Float,
            is Double -> "d" + java.lang.Long.toHexString((v as Number).toDouble().toRawBits())
            is Set<*> -> "l" + JSONArray(v)
            else -> null
        }

    private fun invoke(a: Activity, r: JSONObject, done: (Any?, String?) -> Unit) {
        val context = a.applicationContext
        io.launch {
            try {
                val shared = r.getBoolean("shared")
                val prefix = r.getString("prefix")
                val name =
                    (r.opt("androidFile") as? String ?: r.getString("name")).ifEmpty {
                        if (shared) context.packageName + "_preferences" else "rs.maui.preference"
                    }
                val edits = r.getJSONObject("edits")
                val output = JSONObject()
                fun put(key: String, v: Any?) {
                    if (!key.startsWith(prefix)) return
                    if (v is Int || v is Float || v is Set<*>) {
                        val allow = r.optJSONArray("allowed") ?: return
                        if (
                            (0 until allow.length()).none {
                                allow.getString(it) == key.removePrefix(prefix)
                            }
                        )
                            return
                    }
                    encode(v)?.let { output.put(key, it) }
                }
                if (shared) {
                    val file = context.getSharedPreferences(name, Context.MODE_PRIVATE)
                    val e = file.edit()
                    for (k in edits.keys()) {
                        val raw = edits.opt(k) as? String
                        val v = raw?.drop(1) ?: ""
                        when (raw?.first()) {
                            null -> e.remove(k)
                            'b' -> e.putBoolean(k, v.toBoolean())
                            'i' -> e.putLong(k, v.toLong())
                            's' -> e.putString(k, if (v.startsWith(mark)) mark + raw else v)
                            else -> e.putString(k, mark + raw)
                        }
                    }
                    if (edits.length() > 0) check(e.commit())
                    file.all.forEach { (k, v) -> put(k, v) }
                } else {
                    val file =
                        stores.getOrPut(name) {
                            PreferenceDataStoreFactory.create {
                                context.preferencesDataStoreFile(name)
                            }
                        }
                    val values =
                        if (edits.length() == 0) file.data.first()
                        else
                            file.edit { e ->
                                for (k in edits.keys()) {
                                    val raw = edits.opt(k) as? String
                                    val v = raw?.drop(1) ?: ""
                                    e.remove(stringPreferencesKey(k))
                                    when (raw?.first()) {
                                        null -> Unit
                                        'b' -> e[booleanPreferencesKey(k)] = v.toBoolean()
                                        'i' -> e[longPreferencesKey(k)] = v.toLong()
                                        'd' ->
                                            e[doublePreferencesKey(k)] =
                                                Double.fromBits(v.toULong(16).toLong())
                                        's' ->
                                            e[stringPreferencesKey(k)] =
                                                if (v.startsWith(mark)) mark + raw else v
                                        else -> e[stringPreferencesKey(k)] = mark + raw
                                    }
                                }
                            }
                    values.asMap().forEach { (k, v) -> put(k.name, v) }
                }
                done(output, null)
            } catch (e: Exception) {
                done(null, MauiPluginHost.failure(e))
            }
        }
    }
}
