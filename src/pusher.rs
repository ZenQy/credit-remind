use crate::error::{AppError, AppResult};
use crate::models::Channel;
use serde_json::Value;

/// 占位符替换：将模板中的 {bank} 替换为实际银行名
pub fn apply_placeholders(template: &str, bank: &str) -> String {
    template.replace("{bank}", bank)
}

/// 发送推送：支持 json / form 两种 Content-Type
pub async fn send(channel: &Channel, bank: &str) -> AppResult<()> {
    let body_str = apply_placeholders(&channel.post_data, bank);

    let res = match channel.content_type.as_str() {
        "json" => {
            // 模板整体作为 JSON body
            let client = reqwest::Client::new();
            client
                .post(&channel.url)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body_str)
                .send()
                .await
                .map_err(|e| AppError::Pusher(format!("请求失败: {e}")))?
        }
        "form" => {
            // 模板解析为键值对后 urlencode
            let pairs = parse_form_template(&body_str)?;
            let client = reqwest::Client::new();
            client
                .post(&channel.url)
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .form(&pairs)
                .send()
                .await
                .map_err(|e| AppError::Pusher(format!("请求失败: {e}")))?
        }
        _ => return Err(AppError::BadRequest("Content-Type 仅支持 json / form".into())),
    };

    if !res.status().is_success() {
        return Err(AppError::Pusher(format!(
            "渠道返回状态: {}",
            res.status()
        )));
    }
    Ok(())
}

/// 解析 form 模板（JSON 对象或 key=value;key=value）
fn parse_form_template(s: &str) -> AppResult<Vec<(String, String)>> {
    // 优先尝试 JSON 对象
    if let Ok(v) = serde_json::from_str::<Value>(s) {
        if let Some(obj) = v.as_object() {
            return Ok(obj
                .iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        v.as_str().unwrap_or(&v.to_string()).to_string(),
                    )
                })
                .collect());
        }
    }
    // 兼容 key=value,key=value
    s.split(',')
        .map(|pair| {
            let (k, v) = pair.trim().split_once('=').ok_or_else(|| {
                AppError::BadRequest("form 模板格式应为 key=value 或 JSON 对象".into())
            })?;
            Ok((k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_replacement() {
        assert_eq!(apply_placeholders("银行={bank}", "招商银行"), "银行=招商银行");
        assert_eq!(apply_placeholders("{bank} fee", "中信银行"), "中信银行 fee");
        assert_eq!(apply_placeholders("no placeholder", "x"), "no placeholder");
    }

    #[test]
    fn form_template_json() {
        let pairs = parse_form_template(r#"{"bank":"{bank}","amount":100}"#).unwrap();
        assert_eq!(pairs.len(), 2);
        assert!(pairs.contains(&("bank".to_string(), "{bank}".to_string())));
        assert!(pairs.contains(&("amount".to_string(), "100".to_string())));
    }

    #[test]
    fn form_template_kv() {
        let pairs = parse_form_template("bank={bank},amount=100").unwrap();
        assert_eq!(pairs.len(), 2);
    }
}
