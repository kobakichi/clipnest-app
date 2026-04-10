use regex::RegexSet;
use zeroize::Zeroizing;

/// 機密データの種別
#[derive(Debug, Clone, PartialEq)]
pub enum SensitiveKind {
    PasswordManager,
    CreditCard,
    ApiKey,
    PersonalInfo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SensitivityLevel {
    Safe,
    Sensitive(SensitiveKind),
}

pub struct SensitivityDetector {
    pattern_set: RegexSet,
    blocked_bundle_ids: Vec<String>,
}

impl SensitivityDetector {
    pub fn new(extra_blocked_ids: Vec<String>) -> Self {
        let patterns = vec![
            // クレジットカード番号 (Luhnは別途チェック)
            r"\b(?:4[0-9]{12}(?:[0-9]{3})?|5[1-5][0-9]{14}|3[47][0-9]{13}|3(?:0[0-5]|[68][0-9])[0-9]{11}|6(?:011|5[0-9]{2})[0-9]{12})\b",
            // AWS Access Key
            r"\bAKIA[0-9A-Z]{16}\b",
            // GitHub Token
            r"\bghp_[0-9A-Za-z]{36}\b",
            r"\bgho_[0-9A-Za-z]{36}\b",
            r"\bghr_[0-9A-Za-z]{36}\b",
            // Slack Token
            r"\bxox[baprs]-[0-9A-Za-z\-]{10,48}\b",
            // メールアドレス (単体では機密扱いしないが組み合わせで判定)
            // マイナンバー (12桁数字)
            r"\b[0-9]{4}[- ]?[0-9]{4}[- ]?[0-9]{4}\b",
            // JWT
            r"\beyJ[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+\b",
            // Private Key header
            r"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----",
        ];

        let pattern_set = RegexSet::new(&patterns).expect("Invalid regex patterns");

        let mut blocked = default_blocked_bundle_ids();
        blocked.extend(extra_blocked_ids);

        Self {
            pattern_set,
            blocked_bundle_ids: blocked,
        }
    }

    /// ソースアプリのBundle IDで即時除外判定
    pub fn is_blocked_source(&self, bundle_id: &str) -> bool {
        self.blocked_bundle_ids.iter().any(|id| id == bundle_id)
    }

    /// コンテンツをスキャンして機密度を判定
    pub fn classify(&self, content: &Zeroizing<String>) -> SensitivityLevel {
        let text = content.as_str();

        // 正規表現パターンマッチ
        if self.pattern_set.is_match(text) {
            // クレカ番号はLuhn検証を追加
            if self.contains_credit_card(text) {
                return SensitivityLevel::Sensitive(SensitiveKind::CreditCard);
            }
            return SensitivityLevel::Sensitive(SensitiveKind::ApiKey);
        }

        // 高エントロピー文字列検出 (APIキー・トークン類)
        if self.is_high_entropy_token(text) {
            return SensitivityLevel::Sensitive(SensitiveKind::ApiKey);
        }

        SensitivityLevel::Safe
    }

    fn contains_credit_card(&self, text: &str) -> bool {
        // 数字列を抽出してLuhn検証
        let digits_only: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        for len in [13usize, 14, 15, 16, 19] {
            if digits_only.len() >= len {
                let chunk = &digits_only[..len];
                if luhn_check(chunk) {
                    return true;
                }
            }
        }
        false
    }

    fn is_high_entropy_token(&self, text: &str) -> bool {
        // スペースなしで32文字以上の英数字記号列
        let token_like: String = text
            .split_whitespace()
            .find(|w| w.len() >= 32)
            .unwrap_or("")
            .to_string();

        if token_like.is_empty() {
            return false;
        }

        shannon_entropy(&token_like) > 4.5
    }
}

/// Luhnアルゴリズム
fn luhn_check(digits: &str) -> bool {
    let mut sum = 0u32;
    let mut double = false;

    for c in digits.chars().rev() {
        let Some(d) = c.to_digit(10) else {
            return false;
        };
        let n = if double {
            let doubled = d * 2;
            if doubled > 9 {
                doubled - 9
            } else {
                doubled
            }
        } else {
            d
        };
        sum += n;
        double = !double;
    }

    sum % 10 == 0
}

/// シャノンエントロピー計算
fn shannon_entropy(s: &str) -> f64 {
    let len = s.len() as f64;
    if len == 0.0 {
        return 0.0;
    }

    let mut freq = [0u32; 256];
    for b in s.bytes() {
        freq[b as usize] += 1;
    }

    freq.iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / len;
            -p * p.log2()
        })
        .sum()
}

pub fn default_blocked_bundle_ids() -> Vec<String> {
    vec![
        "com.agilebits.onepassword7".to_string(),
        "com.agilebits.onepassword-osx".to_string(),
        "com.1password.1password".to_string(),
        "com.dashlane.dashlane".to_string(),
        "com.lastpass.lastpass".to_string(),
        "in.sinew.Enpass-Desktop".to_string(),
        "com.apple.keychainaccess".to_string(),
        "org.keepassxc.keepassxc".to_string(),
        "com.bitwarden.desktop".to_string(),
        "com.apple.security.screencredential".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_luhn_valid() {
        assert!(luhn_check("4532015112830366")); // Visa test number
        assert!(luhn_check("5425233430109903")); // Mastercard test
    }

    #[test]
    fn test_luhn_invalid() {
        assert!(!luhn_check("1234567890123456"));
    }

    #[test]
    fn test_entropy_high() {
        // ランダムなbase64文字列は高エントロピー
        assert!(shannon_entropy("aB3xK9mPqR7nL2eY5wJ8cH1vU4tZ6sD0") > 4.5);
    }

    #[test]
    fn test_blocked_source() {
        let detector = SensitivityDetector::new(vec![]);
        assert!(detector.is_blocked_source("com.1password.1password"));
        assert!(!detector.is_blocked_source("com.apple.safari"));
    }

    #[test]
    fn test_jwt_detection() {
        let detector = SensitivityDetector::new(vec![]);
        let jwt = Zeroizing::new(
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U".to_string()
        );
        assert_eq!(
            detector.classify(&jwt),
            SensitivityLevel::Sensitive(SensitiveKind::ApiKey)
        );
    }
}
