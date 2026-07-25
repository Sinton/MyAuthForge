use crate::DomainError;
use anyhow::Result;
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::Deserializer;
use serde_json::Value;
use std::io::Read;

pub(super) fn stream_sub2api<R, F>(reader: R, on_account: &mut F) -> Result<Value>
where
    R: Read,
    F: FnMut(Value) -> Result<()>,
{
    let mut deserializer = serde_json::Deserializer::from_reader(reader);
    let proxies = RootSeed { on_account }
        .deserialize(&mut deserializer)
        .map_err(|error| {
            DomainError::validation(
                "invalid_sub2api_json",
                format!("Sub2API JSON 解析失败: {error}"),
            )
            .with_source(error)
        })?;
    deserializer.end().map_err(|error| {
        DomainError::validation(
            "invalid_sub2api_trailing_content",
            format!("Sub2API JSON 尾部包含无效内容: {error}"),
        )
        .with_source(error)
    })?;
    Ok(proxies)
}

struct RootSeed<'a, F> {
    on_account: &'a mut F,
}

impl<'de, F> DeserializeSeed<'de> for RootSeed<'_, F>
where
    F: FnMut(Value) -> Result<()>,
{
    type Value = Value;

    fn deserialize<D>(self, deserializer: D) -> std::result::Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(RootVisitor {
            on_account: self.on_account,
        })
    }
}

struct RootVisitor<'a, F> {
    on_account: &'a mut F,
}

impl<'de, F> Visitor<'de> for RootVisitor<'_, F>
where
    F: FnMut(Value) -> Result<()>,
{
    type Value = Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("包含 accounts 数组的 Sub2API JSON 对象")
    }

    fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut proxies = Value::Array(Vec::new());
        let mut found_accounts = false;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "accounts" => {
                    map.next_value_seed(AccountsSeed {
                        on_account: self.on_account,
                    })?;
                    found_accounts = true;
                }
                "proxies" => proxies = map.next_value()?,
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        if !found_accounts {
            return Err(serde::de::Error::missing_field("accounts"));
        }
        Ok(proxies)
    }
}

struct AccountsSeed<'a, F> {
    on_account: &'a mut F,
}

impl<'de, F> DeserializeSeed<'de> for AccountsSeed<'_, F>
where
    F: FnMut(Value) -> Result<()>,
{
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> std::result::Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(AccountsVisitor {
            on_account: self.on_account,
        })
    }
}

struct AccountsVisitor<'a, F> {
    on_account: &'a mut F,
}

impl<'de, F> Visitor<'de> for AccountsVisitor<'_, F>
where
    F: FnMut(Value) -> Result<()>,
{
    type Value = ();

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Sub2API accounts 数组")
    }

    fn visit_seq<A>(self, mut sequence: A) -> std::result::Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while let Some(account) = sequence.next_element::<Value>()? {
            (self.on_account)(account).map_err(serde::de::Error::custom)?;
        }
        Ok(())
    }
}
