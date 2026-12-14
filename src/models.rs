use serde::{Deserialize, Serialize};

/// 信用卡
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Card {
    pub id: Option<i64>,
    pub bank: String,
    pub limit: f64,
    pub billing_day: i32,
    /// 'fixed' | 'after_billing'
    pub due_day_type: String,
    pub due_day_value: i32,
    pub annual_fee: f64,
    pub annual_fee_month: i32,
    pub annual_fee_day: i32,
    /// JSON 字符串：{"advance_days":0..31,"hh_mm":"09:00","channel_id":null|number}
    pub due_remind: Option<String>,
    pub fee_remind: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// 推送渠道
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Channel {
    pub id: Option<i64>,
    pub name: String,
    pub url: String,
    /// 'json' | 'form'
    pub content_type: String,
    pub post_data: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// 提醒配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemindConfig {
    pub advance_days: i32,
    pub hh_mm: String,
    pub channel_id: Option<i64>,
}

fn is_hh_mm(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 || parts[0].len() != 2 || parts[1].len() != 2 {
        return false;
    }
    if !parts[0].chars().all(|c| c.is_ascii_digit()) || !parts[1].chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let h: u32 = parts[0].parse().unwrap_or(99);
    let m: u32 = parts[1].parse().unwrap_or(99);
    (0..24).contains(&h) && (0..60).contains(&m)
}

impl Card {
    pub fn validate(&self) -> Result<(), String> {
        if self.bank.trim().is_empty() {
            return Err("所属银行不能为空".into());
        }
        if self.limit < 0.0 {
            return Err("额度不能为负".into());
        }
        if !(1..=31).contains(&self.billing_day) {
            return Err("账单日必须在 1-31".into());
        }
        match self.due_day_type.as_str() {
            "fixed" => {
                if !(1..=31).contains(&self.due_day_value) {
                    return Err("固定还款日必须在 1-31".into());
                }
            }
            "after_billing" => {
                if self.due_day_value < 1 {
                    return Err("账单日后天数必须 >= 1".into());
                }
            }
            _ => return Err("还款日模式无效".into()),
        }
        if !(1..=12).contains(&self.annual_fee_month) {
            return Err("年费月必须在 1-12".into());
        }
        if !(1..=31).contains(&self.annual_fee_day) {
            return Err("年费日必须在 1-31".into());
        }
        Ok(())
    }
}

impl Channel {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("渠道名称不能为空".into());
        }
        if self.url.trim().is_empty() {
            return Err("渠道 URL 不能为空".into());
        }
        if self.content_type != "json" && self.content_type != "form" {
            return Err("Content-Type 仅支持 json / form".into());
        }
        if self.post_data.trim().is_empty() {
            return Err("POST data 不能为空".into());
        }
        Ok(())
    }
}

impl RemindConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !(0..=31).contains(&self.advance_days) {
            return Err("提醒提前天数必须在 0-31".into());
        }
        if !is_hh_mm(&self.hh_mm) {
            return Err("时间格式必须为 HH:MM".into());
        }
        Ok(())
    }
}
