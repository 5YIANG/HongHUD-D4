//! Source identity is independent of language, local variant selection and tracking parameters.
use super::{json, parse_entry, Result, Url, Value, STANDARD};
use base64::Engine;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug)]
pub struct Source {
    pub id: String,
    pub label: &'static str,
    pub page: Url,
    pub load: Url,
    pub index: Option<usize>,
    pub variant: Option<String>,
    pub article: bool,
    pub referring_page: Option<Url>,
}

fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 240
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn positive(s: &str) -> Result<usize> {
    if !s.bytes().all(|v| v.is_ascii_digit()) {
        return Err("方案编号格式错误".into());
    }
    Ok(s.parse::<usize>().map_err(|_| "方案编号格式错误")?)
}
impl Source {
    pub fn parse(s: &str) -> Result<Self> {
        let s = s.trim();
        if let Ok((id, index)) = parse_entry(s) {
            let page = Url::parse(&format!("https://www.d2core.com/d4/planner?bd={id}"))?;
            return Ok(Self {
                id,
                label: "暗黑核",
                page: page.clone(),
                load: page,
                index,
                variant: None,
                article: false,
                referring_page: None,
            });
        }
        if s.len() > 2048 || s.contains('\\') || s.chars().any(char::is_control) {
            return Err("分享链接格式无效".into());
        }
        let input = Url::parse(s).map_err(|_| "请粘贴支持的构筑链接或暗黑核编号")?;
        if input.scheme() != "https"
            || input.port().is_some()
            || !input.username().is_empty()
            || input.password().is_some()
        {
            return Err("需要公开的 HTTPS 构筑链接".into());
        }
        let path: Vec<_> = input
            .path()
            .trim_end_matches('/')
            .split('/')
            .skip(1)
            .collect();
        if !path.iter().all(|s| slug(s)) {
            return Err("构筑链接路径无效".into());
        }
        let host = input
            .host_str()
            .unwrap_or_default()
            .strip_prefix("www.")
            .unwrap_or(input.host_str().unwrap_or_default());
        let query = |k: &str| {
            input
                .query_pairs()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.into_owned())
        };
        let mut index = None;
        let mut variant = None;
        let mut article = false;
        let (label, code, identity) = match (host, path.as_slice()) {
            ("maxroll.gg", ["d4", "planner", key]) => {
                if let Some(fragment) = input.fragment().filter(|v| !v.is_empty()) {
                    variant = Some(positive(fragment)?.to_string());
                }
                ("Maxroll", "mr", key.to_string())
            }
            ("maxroll.gg", ["d4", "build-guides", key]) => {
                article = true;
                ("Maxroll", "mg", key.to_string())
            }
            ("d4builds.gg", ["builds", key]) => {
                index = query("var").as_deref().map(positive).transpose()?;
                ("D4Builds", "db", key.to_string())
            }
            (
                "mobalytics.gg",
                ["diablo-4", "builds", _]
                | ["diablo-4", "profile", _, "builds", _]
                | ["diablo-4", "planner", "builds", _],
            ) => {
                variant = input.query_pairs().find_map(|(key, v)| {
                    key.starts_with("ws-")
                        .then(|| v.strip_prefix("activeVariantId,").map(str::to_owned))
                        .flatten()
                });
                ("Mobalytics", "mo", path.join("/"))
            }
            ("mobalytics.gg", ["diablo-4", "guides" | "news", _]) => {
                article = true;
                ("Mobalytics", "mg", path.join("/"))
            }
            ("infinitybuilds.gg", [lang, "builds", key]) if lang.len() <= 5 => {
                variant = query("variant");
                ("InfinityBuilds", "ib", key.to_string())
            }
            ("infinitybuilds.gg", [lang, "news", _]) if lang.len() <= 5 => {
                article = true;
                ("InfinityBuilds", "ig", path.join("/"))
            }
            ("infinitybuilds.gg", [lang, "guides", key]) if lang.len() <= 5 => {
                article = true;
                ("InfinityBuilds", "ig", key.to_string())
            }
            _ => return Err("不支持此来源或链接类型".into()),
        };
        if variant.as_deref().is_some_and(|v| !slug(v)) {
            return Err("变体标识无效".into());
        }
        let digest = Sha256::digest(format!("{label}/{identity}").as_bytes());
        let suffix: String = digest[..14].iter().map(|b| format!("{b:02x}")).collect();
        let id = format!("{code}_{suffix}");
        let slash = if label == "D4Builds" { "/" } else { "" };
        let page = Url::parse(&format!("https://{host}/{}{slash}", path.join("/")))?;
        let load = if label == "Maxroll" && !article {
            Url::parse(&format!(
                "https://planners.maxroll.gg/profiles/d4/{identity}"
            ))?
        } else {
            page.clone()
        };
        Ok(Self {
            id,
            label,
            page,
            load,
            index,
            variant,
            article,
            referring_page: None,
        })
    }

    pub fn article_url(value: &Value) -> Option<Url> {
        let site = Self::parse(value.as_str()?).ok()?;
        site.article.then_some(site.page)
    }

    pub fn saved(b: &Value) -> Result<Self> {
        let id = b["bd"].as_str().ok_or("无构筑编号")?;
        let s = Self::parse(b["source"]["url"].as_str().unwrap_or(id))?;
        if s.id != id || s.article || (s.label != "暗黑核" && b["source"]["platform"] != s.label)
        {
            return Err("缓存来源与构筑不符".into());
        }
        Ok(s)
    }
    pub fn resolve(&self, b: &Value) -> Result<Option<usize>> {
        let Some(v) = &self.variant else {
            return Ok(self.index);
        };
        let variants = b["variants"].as_array().ok_or("缺少变体")?;
        // A legacy zero-based cache may include hidden profiles. Force a
        // fresh read for a numbered link rather than opening the wrong build.
        if self.label == "Maxroll" && b["variants"][0]["source"]["variantId"] == "0" {
            return Err("旧版 Maxroll 方案编号需要重新读取".into());
        }
        let mut ids = variants
            .iter()
            .enumerate()
            .filter(|(_, row)| row["source"]["variantId"] == v.as_str());
        let (i, _) = ids.next().ok_or("分享链接指定的变体已不存在")?;
        if ids.next().is_some() {
            return Err("变体标识重复".into());
        }
        Ok(Some(i))
    }
    pub fn link(&self, b: &Value, i: usize) -> Url {
        let mut u = self.page.clone();
        let var = b["variants"][i]["source"]["variantId"]
            .as_str()
            .filter(|s| slug(s));
        match self.label {
            "暗黑核" => {
                u.query_pairs_mut().append_pair("var", &(i + 1).to_string());
            }
            "D4Builds" => {
                u.query_pairs_mut().append_pair("var", &i.to_string());
            }
            "InfinityBuilds" => {
                if let Some(v) = var {
                    u.query_pairs_mut().append_pair("variant", v);
                }
            }
            "Maxroll" => {
                if let Some(v) = var.filter(|_| b["variants"][0]["source"]["variantId"] != "0") {
                    u.set_fragment(Some(v));
                }
            }
            "Mobalytics" => {
                if let Some(v) = var {
                    u.query_pairs_mut()
                        .append_pair("ws-ngf5-1", &format!("activeVariantId,{v}"));
                }
            }
            _ => (),
        }
        u
    }
    pub fn accepts(&self, uri: &str) -> bool {
        Url::parse(uri).is_ok_and(|u| {
            u.origin() == self.load.origin()
                && u.username().is_empty()
                && u.password().is_none()
                && u.path().trim_end_matches('/') == self.load.path().trim_end_matches('/')
        })
    }
    pub fn script(&self) -> String {
        let projection = include_str!("../web/read_build.js");
        let icons = include_str!("../../shared/catalog.json");
        let id = json!(self.id);
        if self.label == "暗黑核" {
            return format!("{projection}({id},{icons},true)");
        }
        let options = json!({"id":self.id,"url":self.page.as_str(),"platform":self.label,"article":self.article,"load":self.load.as_str()});
        let adapter = match self.label {
            "Maxroll" => include_str!("../web/import/maxroll.js"),
            "D4Builds" => include_str!("../web/import/d4builds.js"),
            "Mobalytics" => include_str!("../web/import/mobalytics.js"),
            _ => include_str!("../web/import/infinitybuilds.js"),
        };
        let shared = include_str!("../web/import/web_catalog.js");
        let bootstrap = include_str!("../web/import/bootstrap.js");
        let data = STANDARD.encode(include_bytes!("../../../data/import-catalog.json.gz"));
        format!("{bootstrap}({options},{adapter},{shared},{projection},{icons},'{data}')")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variant_ids_survive_renames_and_fail_closed_on_removal() {
        let old = json!({"source":{"platform":"Mobalytics"},"variants":[{"name":"A","source":{"variantId":"5"}}]});
        let mut new = json!({"source":{"platform":"Mobalytics"},"variants":[{"name":"A","source":{"variantId":"9"}},{"name":"B","source":{"variantId":"5"}}]});
        assert_eq!(crate::guide_import::match_plan(&old, 0, &new), Some(1));
        new["variants"][1]["source"]["variantId"] = json!("6");
        assert_eq!(crate::guide_import::match_plan(&old, 0, &new), None);
        assert!(Source::article_url(&json!("https://evil.example/d4/build-guides/test")).is_none());
        assert!(Source::article_url(&json!("https://maxroll.gg/d4/planner/test")).is_none());
    }
    #[test]
    fn season_roundups_are_articles() {
        let ib = "https://infinitybuilds.gg/zh/news/five-diablo-4-classes-have-already-cleared-tier-150-in-season-16";
        assert_eq!(Source::article_url(&json!(ib)).unwrap().as_str(), ib);
        assert!(Source::parse("https://infinitybuilds.gg/zh/news").is_err());
        let url = "https://mobalytics.gg/diablo-4/news/best-season-16-leveling-builds";
        assert_eq!(Source::article_url(&json!(url)).unwrap().as_str(), url);
        assert!(Source::parse("https://mobalytics.gg/diablo-4/news").is_err());
        assert!(Source::parse("https://mobalytics.gg/diablo-4/news/foo/bar").is_err());
    }
    #[test]
    fn maxroll_visible_numbers_and_legacy_cache() {
        let url = "https://maxroll.gg/d4/planner/k1230j03#3";
        let plan = Source::parse(url).unwrap();
        let variants = |first: usize| json!({"variants": (first..first+3)
            .map(|id| json!({"source":{"variantId":id.to_string()}})).collect::<Vec<_>>()});
        assert_eq!(plan.resolve(&variants(1)).unwrap(), Some(2));
        assert_eq!(plan.link(&variants(1), 2).as_str(), url);
        assert!(plan.resolve(&variants(0)).is_err());
        assert_eq!(plan.link(&variants(0), 2).fragment(), None);
    }
    #[test]
    fn links() {
        let db = Source::parse("https://d4builds.gg/builds/abc/?var=0").unwrap();
        assert_eq!(db.index, Some(0));
        assert_eq!(
            db.id,
            Source::parse("https://d4builds.gg/builds/abc?var=1")
                .unwrap()
                .id
        );
        assert!(crate::build_cache::valid_id(&db.id));
        let plan = Source::parse("https://infinitybuilds.gg/en/builds/abc?variant=v-a").unwrap();
        assert_ne!(plan.id, db.id);
        assert_eq!(
            plan.id,
            Source::parse("https://infinitybuilds.gg/fr/builds/abc")
                .unwrap()
                .id
        );
        assert_eq!(
            plan.resolve(&json!({"variants":[{},{"source":{"variantId":"v-a"}}]}))
                .unwrap(),
            Some(1)
        );
        assert!(plan.resolve(&json!({"variants":[]})).is_err());
        assert!(
            Source::parse("https://maxroll.gg/d4/build-guides/test")
                .unwrap()
                .article
        );
        let mo = Source::parse(
            "https://mobalytics.gg/diablo-4/builds/test?ws-ngf5-1=activeVariantId%2C10",
        )
        .unwrap();
        assert_eq!(mo.variant.as_deref(), Some("10"));
        for invalid in [
            "https://mobalytics.gg.evil/diablo-4/builds/x",
            "https://x@maxroll.gg/d4/planner/x",
            "https://d4builds.gg/builds/a/?var=-2",
            "https://d4builds.gg/builds/a%2Fb",
            "https://maxroll.gg:8443/d4/planner/id",
            "https://d4builds.gg/builds/x?var=",
        ] {
            assert!(Source::parse(invalid).is_err(), "{invalid}");
        }
    }
}
