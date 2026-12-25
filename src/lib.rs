//! Typed preferences with private key spaces and optional synchronous reads.
mod bridge;
#[cfg(feature = "devtools")]
mod inspector;
#[cfg(feature = "devtools")]
pub use inspector::Inspector;
#[cfg(any(
    windows,
    target_os = "freebsd",
    all(target_os = "linux", not(target_env = "ohos"))
))]
mod desktop;

use anyhow::{Result, bail, ensure};
use async_lock::Mutex;
use maui_plugin::Services;
use serde_json::json;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    Strings(Vec<String>),
}
macro_rules! value_types { ($($ty:ty => $v:ident),*)=>{$(
impl From<$ty> for Value {fn from(value:$ty)->Self{Self::$v(value)}}
impl TryFrom<Value> for $ty {type Error=anyhow::Error;fn try_from(value:Value)->Result<Self>{
    if let Value::$v(v)=value { Ok(v) }else{bail!("expected {}",stringify!($ty))}
}}
)*} }
value_types!(bool=>Bool,i64=>Int,f64=>Double,String=>String,Vec<String> => Strings);
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::String(s.into())
    }
}
pub type Map = BTreeMap<String, Value>;
pub type CacheValues = Rc<RefCell<Map>>;
impl Value {
    // Integer decimal strings and IEEE bits avoid loss in JavaScript and XML.
    fn encode(&self) -> String {
        match self {
            Self::Int(v) => format!("i{v}"),
            Self::Double(v) => format!("d{:016x}", v.to_bits()),
            Self::Bool(v) => format!("b{v}"),
            Self::String(v) => format!("s{v}"),
            Self::Strings(v) => format!("l{}", json!(v)),
        }
    }
    fn decode(s: String) -> Result<Self> {
        let Some((tag, v)) = s.split_at_checked(1) else {
            bail!("invalid stored value")
        };
        Ok(match tag {
            "i" => Self::Int(v.parse()?),
            "d" => Self::Double(f64::from_bits(u64::from_str_radix(v, 16)?)),
            "b" => Self::Bool(v.parse()?),
            "s" => Self::String(v.into()),
            "l" => Self::Strings(serde_json::from_str(v)?),
            _ => bail!("unknown preference type"),
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AndroidBackend {
    #[default]
    DataStore,
    SharedPreferences,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub store: String,
    pub prefix: Option<String>,
    pub apple_suite: Option<String>,
    pub android_backend: AndroidBackend,
    pub android_file: Option<String>,
    pub desktop_file: Option<String>,
    pub allowed: Option<BTreeSet<String>>,
}
#[derive(Clone)]
enum Backend {
    Memory(Rc<RefCell<BTreeMap<String, String>>>),
    Host(bridge::Bridge),
}
#[derive(Clone)]
pub struct Preference {
    backend: Backend,
    options: Options,
    serial: Rc<Mutex<()>>,
    shared: Rc<RefCell<std::rc::Weak<RefCell<Map>>>>,
    #[cfg(feature = "devtools")]
    opened: Rc<RefCell<Vec<Options>>>,
}
impl Preference {
    pub fn memory() -> Self {
        Self {
            backend: Backend::Memory(Default::default()),
            options: Options::default(),
            serial: Default::default(),
            shared: Default::default(),
            #[cfg(feature = "devtools")]
            opened: Default::default(),
        }
    }
    pub fn open(&self, options: Options) -> Result<Self> {
        for name in [
            Some(&options.store),
            options.android_file.as_ref(),
            options.desktop_file.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            ensure!(
                !name.contains(['/', '\\', ':', '\0']) && !matches!(name.as_str(), "." | ".."),
                "invalid store name"
            );
        }
        #[cfg(feature = "devtools")]
        if options != Options::default() && !self.opened.borrow().contains(&options) {
            self.opened.borrow_mut().push(options.clone());
        }
        Ok(Self {
            options,
            shared: Default::default(),
            ..self.clone()
        })
    }
    fn accepts(&self, key: &str) -> bool {
        self.options
            .allowed
            .as_ref()
            .is_none_or(|a| a.contains(key))
    }
    fn prefix(&self) -> String {
        let o = &self.options;
        let prefix = o.prefix.as_deref().unwrap_or("rs.maui.preference.");
        if !o.store.is_empty()
            && (matches!(self.backend, Backend::Memory(_)) || cfg!(target_arch = "wasm32"))
        {
            return format!("rs.maui.store.{}:{}:{prefix}", o.store.len(), o.store);
        }
        prefix.into()
    }
    async fn exchange(
        &self,
        edits: BTreeMap<String, Option<String>>,
    ) -> Result<BTreeMap<String, String>> {
        match &self.backend {
            Backend::Memory(data) => {
                let mut data = data.borrow_mut();
                for (k, v) in edits {
                    if let Some(v) = v {
                        data.insert(k, v);
                    } else {
                        data.remove(&k);
                    }
                }
                Ok(data.clone())
            }
            Backend::Host(host) => {
                let o = &self.options;
                let data=host.call(json!({"name":o.store,"suite":o.apple_suite,"file":o.desktop_file,
                    "androidFile":o.android_file,"shared":matches!(o.android_backend,AndroidBackend::SharedPreferences),
                    "edits":edits,"prefix":self.prefix(),"allowed":o.allowed})).await?;
                Ok(serde_json::from_value(data)?)
            }
        }
    }
    async fn load(&self) -> Result<Map> {
        let prefix = self.prefix();
        self.exchange(Default::default())
            .await?
            .into_iter()
            .filter_map(|(key, raw)| {
                let key = key.strip_prefix(&prefix)?;
                self.accepts(key)
                    .then(|| Value::decode(raw).map(|v| (key.to_owned(), v)))
            })
            .collect()
    }
    async fn write(&self, edits: BTreeMap<String, Option<Value>>) -> Result<()> {
        let prefix = self.prefix();
        let mut changes = BTreeMap::new();
        for (key, value) in edits {
            ensure!(self.accepts(&key), "key not allowed");
            changes.insert(format!("{prefix}{key}"), value.map(|v| v.encode()));
        }
        if !changes.is_empty() {
            self.exchange(changes).await?;
        }
        Ok(())
    }
    pub async fn all(&self) -> Result<Map> {
        let _lock = self.serial.lock().await;
        self.load().await
    }
    pub async fn keys(&self) -> Result<BTreeSet<String>> {
        Ok(self.all().await?.into_keys().collect())
    }
    pub async fn contains(&self, key: &str) -> Result<bool> {
        Ok(self.get(key).await?.is_some())
    }
    pub async fn get(&self, key: &str) -> Result<Option<Value>> {
        ensure!(self.accepts(key), "key not allowed");
        Ok(self.all().await?.remove(key))
    }
    pub async fn read<T: TryFrom<Value, Error = anyhow::Error>>(
        &self,
        key: &str,
    ) -> Result<Option<T>> {
        self.get(key).await?.map(T::try_from).transpose()
    }
    pub async fn set(&self, key: &str, value: impl Into<Value>) -> Result<()> {
        self.edit([(key.to_owned(), Some(value.into()))].into())
            .await
    }
    pub async fn remove(&self, key: &str) -> Result<()> {
        self.edit([(key.to_owned(), None)].into()).await
    }
    pub async fn edit(&self, changes: BTreeMap<String, Option<Value>>) -> Result<()> {
        let _lock = self.serial.lock().await;
        self.write(changes).await
    }
    pub async fn clear(&self) -> Result<()> {
        let _lock = self.serial.lock().await;
        self.write(self.load().await?.into_keys().map(|k| (k, None)).collect())
            .await
    }
    pub async fn copy_from(&self, source: &Self, completion_key: &str) -> Result<bool> {
        ensure!(self.accepts(completion_key), "completion key not allowed");
        if self.contains(completion_key).await? {
            return Ok(false);
        }
        let src = source.all().await?;
        let _lock = self.serial.lock().await;
        if self.load().await?.contains_key(completion_key) {
            return Ok(false);
        }
        let mut edits: BTreeMap<_, _> = src
            .into_iter()
            .filter(|(k, _)| self.accepts(k))
            .map(|(k, v)| (k, Some(v)))
            .collect();
        edits.insert(completion_key.into(), Some(true.into()));
        self.write(edits).await?;
        Ok(true)
    }
    pub async fn cached(&self) -> Result<Cache> {
        self.cached_with(Default::default()).await
    }
    /// Replace the supplied map with the visible keys. This does not write to storage.
    pub async fn cached_with(&self, values: CacheValues) -> Result<Cache> {
        let cache = Cache {
            store: self.clone(),
            values,
        };
        cache.reload().await?;
        Ok(cache)
    }
    /// Reuse a single live cache across clones of this store.
    pub async fn shared_cache(&self) -> Result<Cache> {
        let _guard = self.serial.lock().await;
        let current = self.shared.borrow().upgrade();
        let values = if let Some(values) = current {
            values
        } else {
            let values = Rc::new(RefCell::new(self.load().await?));
            self.shared.replace(Rc::downgrade(&values));
            values
        };
        Ok(Cache {
            store: self.clone(),
            values,
        })
    }
}
#[derive(Clone)]
pub struct Cache {
    store: Preference,
    values: Rc<RefCell<Map>>,
}
struct Rollback<'a> {
    cache: &'a Cache,
    old: Option<Map>,
}
impl Drop for Rollback<'_> {
    fn drop(&mut self) {
        if let Some(m) = self.old.take() {
            self.cache.values.replace(m);
        }
    }
}
impl Cache {
    pub fn get(&self, key: &str) -> Option<Value> {
        self.values.borrow().get(key).cloned()
    }
    pub fn all(&self) -> Map {
        self.values.borrow().clone()
    }
    pub fn keys(&self) -> BTreeSet<String> {
        self.values.borrow().keys().cloned().collect()
    }
    pub async fn reload(&self) -> Result<()> {
        let _lock = self.store.serial.lock().await;
        self.values.replace(self.store.load().await?);
        Ok(())
    }
    pub async fn set(&self, key: &str, value: impl Into<Value>) -> Result<()> {
        self.change(Some((key, Some(value.into())))).await
    }
    pub async fn remove(&self, key: &str) -> Result<()> {
        self.change(Some((key, None))).await
    }
    pub async fn clear(&self) -> Result<()> {
        self.change(None).await
    }
    async fn change(&self, change: Option<(&str, Option<Value>)>) -> Result<()> {
        let _lock = self.store.serial.lock().await;
        let mut rollback = Rollback {
            cache: self,
            old: Some(self.all()),
        };
        let edits = if let Some((key, v)) = change {
            if let Some(value) = v.clone() {
                self.values.borrow_mut().insert(key.into(), value);
            } else {
                self.values.borrow_mut().remove(key);
            }
            [(key.to_owned(), v)].into()
        } else {
            self.values.borrow_mut().clear();
            self.store
                .load()
                .await?
                .into_keys()
                .map(|k| (k, None))
                .collect()
        };
        self.store.write(edits).await?;
        rollback.old = None;
        Ok(())
    }
}
pub fn register(services: &mut Services) -> Result<(), &'static str> {
    let host = bridge::Bridge::new(services)?;
    services
        .register(Rc::new(Preference {
            backend: Backend::Host(host),
            options: Options::default(),
            serial: Default::default(),
            shared: Default::default(),
            #[cfg(feature = "devtools")]
            opened: Default::default(),
        }))
        .map_err(|_| "duplicate Preference")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_ownership_and_scope() {
        futures_lite::future::block_on(async {
            let p = Preference::memory();
            let first = p.shared_cache().await.unwrap();
            let second = p.clone().shared_cache().await.unwrap();
            let other = p
                .open(Options {
                    store: "other".into(),
                    ..Default::default()
                })
                .unwrap()
                .shared_cache()
                .await
                .unwrap();
            first.set("counter", i64::MAX).await.unwrap();
            assert_eq!(second.get("counter"), Some(Value::Int(i64::MAX)));
            assert_eq!(other.get("counter"), None);
            let values = CacheValues::default();
            values.borrow_mut().insert("old".into(), Value::Bool(true));
            let cache = p.cached_with(values.clone()).await.unwrap();
            assert_eq!(cache.keys(), BTreeSet::from(["counter".into()]));
            cache.remove("counter").await.unwrap();
            assert!(values.borrow().is_empty());
        })
    }
    #[test]
    fn scoped_cache_and_migration() {
        futures_lite::future::block_on(async {
            let p = Preference::memory();
            p.set("big", i64::MAX).await.unwrap();
            p.set("extra", "keep").await.unwrap();
            let copy = p
                .open(Options {
                    store: "copy".into(),
                    ..Default::default()
                })
                .unwrap();
            assert!(copy.copy_from(&p, "done").await.unwrap());
            assert!(!copy.copy_from(&p, "done").await.unwrap());
            let cache = p
                .open(Options {
                    allowed: Some(["big".to_owned()].into()),
                    ..Default::default()
                })
                .unwrap()
                .cached()
                .await
                .unwrap();
            assert!(cache.set("other", true).await.is_err());
            assert_eq!(cache.keys().len(), 1);
            cache.clear().await.unwrap();
            assert!(p.contains("extra").await.unwrap());
            assert_eq!(copy.read::<i64>("big").await.unwrap(), Some(i64::MAX));
            assert!(
                p.open(Options {
                    store: "../a".into(),
                    ..Default::default()
                })
                .is_err()
            );
        });
    }
    #[test]
    fn native_round_trip() {
        futures_lite::future::block_on(async {
            let mut s = Services::default();
            register(&mut s).unwrap();
            let p = s
                .get::<Preference>()
                .unwrap()
                .open(Options {
                    store: "rs.maui.preference.tests".into(),
                    ..Default::default()
                })
                .unwrap();
            for v in [
                Value::Double(-0.0),
                i64::MIN.into(),
                true.into(),
                Value::Strings(vec!["1".into(), "1".into()]),
                "\0ß".into(),
                f64::NAN.into(),
            ] {
                p.set("v", v.clone()).await.unwrap();
                assert_eq!(p.get("v").await.unwrap().unwrap().encode(), v.encode());
            }
            p.clear().await.unwrap();
        });
    }
}
