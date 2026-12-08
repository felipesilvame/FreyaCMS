//! Countries and what a deliverable address looks like in them.

use crate::util::Errors;

pub const COUNTRIES: &[(&str, &str)] = &[
    ("AF", "Afghanistan"),
    ("AL", "Albania"),
    ("DZ", "Algeria"),
    ("AD", "Andorra"),
    ("AO", "Angola"),
    ("AG", "Antigua and Barbuda"),
    ("AR", "Argentina"),
    ("AM", "Armenia"),
    ("AU", "Australia"),
    ("AT", "Austria"),
    ("AZ", "Azerbaijan"),
    ("BS", "Bahamas"),
    ("BH", "Bahrain"),
    ("BD", "Bangladesh"),
    ("BB", "Barbados"),
    ("BY", "Belarus"),
    ("BE", "Belgium"),
    ("BZ", "Belize"),
    ("BJ", "Benin"),
    ("BT", "Bhutan"),
    ("BO", "Bolivia"),
    ("BA", "Bosnia and Herzegovina"),
    ("BW", "Botswana"),
    ("BR", "Brazil"),
    ("BN", "Brunei"),
    ("BG", "Bulgaria"),
    ("BF", "Burkina Faso"),
    ("BI", "Burundi"),
    ("KH", "Cambodia"),
    ("CM", "Cameroon"),
    ("CA", "Canada"),
    ("CV", "Cape Verde"),
    ("CF", "Central African Republic"),
    ("TD", "Chad"),
    ("CL", "Chile"),
    ("CN", "China"),
    ("CO", "Colombia"),
    ("KM", "Comoros"),
    ("CG", "Congo"),
    ("CD", "Congo (DRC)"),
    ("CR", "Costa Rica"),
    ("CI", "Côte d'Ivoire"),
    ("HR", "Croatia"),
    ("CU", "Cuba"),
    ("CY", "Cyprus"),
    ("CZ", "Czechia"),
    ("DK", "Denmark"),
    ("DJ", "Djibouti"),
    ("DM", "Dominica"),
    ("DO", "Dominican Republic"),
    ("EC", "Ecuador"),
    ("EG", "Egypt"),
    ("SV", "El Salvador"),
    ("GQ", "Equatorial Guinea"),
    ("ER", "Eritrea"),
    ("EE", "Estonia"),
    ("SZ", "Eswatini"),
    ("ET", "Ethiopia"),
    ("FJ", "Fiji"),
    ("FI", "Finland"),
    ("FR", "France"),
    ("GA", "Gabon"),
    ("GM", "Gambia"),
    ("GE", "Georgia"),
    ("DE", "Germany"),
    ("GH", "Ghana"),
    ("GR", "Greece"),
    ("GD", "Grenada"),
    ("GT", "Guatemala"),
    ("GN", "Guinea"),
    ("GW", "Guinea-Bissau"),
    ("GY", "Guyana"),
    ("HT", "Haiti"),
    ("HN", "Honduras"),
    ("HK", "Hong Kong"),
    ("HU", "Hungary"),
    ("IS", "Iceland"),
    ("IN", "India"),
    ("ID", "Indonesia"),
    ("IR", "Iran"),
    ("IQ", "Iraq"),
    ("IE", "Ireland"),
    ("IL", "Israel"),
    ("IT", "Italy"),
    ("JM", "Jamaica"),
    ("JP", "Japan"),
    ("JO", "Jordan"),
    ("KZ", "Kazakhstan"),
    ("KE", "Kenya"),
    ("KI", "Kiribati"),
    ("KW", "Kuwait"),
    ("KG", "Kyrgyzstan"),
    ("LA", "Laos"),
    ("LV", "Latvia"),
    ("LB", "Lebanon"),
    ("LS", "Lesotho"),
    ("LR", "Liberia"),
    ("LY", "Libya"),
    ("LI", "Liechtenstein"),
    ("LT", "Lithuania"),
    ("LU", "Luxembourg"),
    ("MO", "Macao"),
    ("MG", "Madagascar"),
    ("MW", "Malawi"),
    ("MY", "Malaysia"),
    ("MV", "Maldives"),
    ("ML", "Mali"),
    ("MT", "Malta"),
    ("MH", "Marshall Islands"),
    ("MR", "Mauritania"),
    ("MU", "Mauritius"),
    ("MX", "Mexico"),
    ("FM", "Micronesia"),
    ("MD", "Moldova"),
    ("MC", "Monaco"),
    ("MN", "Mongolia"),
    ("ME", "Montenegro"),
    ("MA", "Morocco"),
    ("MZ", "Mozambique"),
    ("MM", "Myanmar"),
    ("NA", "Namibia"),
    ("NR", "Nauru"),
    ("NP", "Nepal"),
    ("NL", "Netherlands"),
    ("NZ", "New Zealand"),
    ("NI", "Nicaragua"),
    ("NE", "Niger"),
    ("NG", "Nigeria"),
    ("KP", "North Korea"),
    ("MK", "North Macedonia"),
    ("NO", "Norway"),
    ("OM", "Oman"),
    ("PK", "Pakistan"),
    ("PW", "Palau"),
    ("PS", "Palestine"),
    ("PA", "Panama"),
    ("PG", "Papua New Guinea"),
    ("PY", "Paraguay"),
    ("PE", "Peru"),
    ("PH", "Philippines"),
    ("PL", "Poland"),
    ("PT", "Portugal"),
    ("PR", "Puerto Rico"),
    ("QA", "Qatar"),
    ("RO", "Romania"),
    ("RU", "Russia"),
    ("RW", "Rwanda"),
    ("KN", "Saint Kitts and Nevis"),
    ("LC", "Saint Lucia"),
    ("VC", "Saint Vincent and the Grenadines"),
    ("WS", "Samoa"),
    ("SM", "San Marino"),
    ("ST", "São Tomé and Príncipe"),
    ("SA", "Saudi Arabia"),
    ("SN", "Senegal"),
    ("RS", "Serbia"),
    ("SC", "Seychelles"),
    ("SL", "Sierra Leone"),
    ("SG", "Singapore"),
    ("SK", "Slovakia"),
    ("SI", "Slovenia"),
    ("SB", "Solomon Islands"),
    ("SO", "Somalia"),
    ("ZA", "South Africa"),
    ("KR", "South Korea"),
    ("SS", "South Sudan"),
    ("ES", "Spain"),
    ("LK", "Sri Lanka"),
    ("SD", "Sudan"),
    ("SR", "Suriname"),
    ("SE", "Sweden"),
    ("CH", "Switzerland"),
    ("SY", "Syria"),
    ("TW", "Taiwan"),
    ("TJ", "Tajikistan"),
    ("TZ", "Tanzania"),
    ("TH", "Thailand"),
    ("TL", "Timor-Leste"),
    ("TG", "Togo"),
    ("TO", "Tonga"),
    ("TT", "Trinidad and Tobago"),
    ("TN", "Tunisia"),
    ("TR", "Türkiye"),
    ("TM", "Turkmenistan"),
    ("TV", "Tuvalu"),
    ("UG", "Uganda"),
    ("UA", "Ukraine"),
    ("AE", "United Arab Emirates"),
    ("GB", "United Kingdom"),
    ("US", "United States"),
    ("UY", "Uruguay"),
    ("UZ", "Uzbekistan"),
    ("VU", "Vanuatu"),
    ("VA", "Vatican City"),
    ("VE", "Venezuela"),
    ("VN", "Vietnam"),
    ("YE", "Yemen"),
    ("ZM", "Zambia"),
    ("ZW", "Zimbabwe"),
];

pub fn country_name(code: &str) -> &'static str {
    COUNTRIES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(code))
        .map(|(_, name)| *name)
        .unwrap_or("")
}

/// The countries a shop sells to: all of them, or the ones its settings list.
pub fn sold_to(allowed: &[String]) -> Vec<(&'static str, &'static str)> {
    COUNTRIES
        .iter()
        .filter(|(code, _)| allowed.is_empty() || allowed.iter().any(|allowed| allowed == code))
        .copied()
        .collect()
}

/// Countries whose addresses need a state or province to be delivered.
fn needs_region(country: &str) -> bool {
    matches!(country, "US" | "CA" | "AU" | "BR" | "MX" | "IN" | "AR")
}

fn postal_code_is_valid(country: &str, code: &str) -> bool {
    let compact: String = code.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    let digits = |count: usize| compact.len() == count && compact.chars().all(|c| c.is_ascii_digit());
    let shape = |pattern: &str| {
        compact.len() == pattern.len()
            && compact
                .chars()
                .zip(pattern.chars())
                .all(|(c, expected)| match expected {
                    'A' => c.is_ascii_alphabetic(),
                    _ => c.is_ascii_digit(),
                })
    };

    match country {
        "US" => digits(5) || digits(9),
        "CA" => shape("A9A9A9"),
        "MX" | "ES" | "DE" | "FR" | "IT" | "FI" | "TR" => digits(5),
        "BR" => digits(8),
        "AU" | "AT" | "BE" | "CH" | "DK" | "NO" | "HU" => digits(4),
        "NL" => shape("9999AA"),
        "PT" => digits(7),
        "JP" => digits(7),
        "IN" => digits(6),
        "GB" => (5..=7).contains(&compact.len()) && compact.chars().all(|c| c.is_ascii_alphanumeric()),
        // Elsewhere any short code will do, and some countries have none at all.
        _ => compact.len() <= 12 && compact.chars().all(|c| c.is_ascii_alphanumeric()),
    }
}

pub struct Address<'a> {
    pub name: &'a str,
    pub phone: &'a str,
    pub country: &'a str,
    pub region: &'a str,
    pub city: &'a str,
    pub postal_code: &'a str,
    pub line1: &'a str,
}

/// Check an address well enough that a parcel can reach it.
pub fn validate(address: &Address, allowed: &[String], errors: &mut Errors) {
    let mut require = |field: &str, value: &str, message: &str| {
        if value.trim().is_empty() {
            errors.insert(field.to_owned(), message.to_owned());
        }
    };

    require("name", address.name, "Enter your full name.");
    require("line1", address.line1, "Enter your street address.");
    require("city", address.city, "Enter your city.");

    let known = !country_name(address.country).is_empty();
    let sold = allowed.is_empty() || allowed.iter().any(|code| code == address.country);
    if !known {
        errors.insert("country".into(), "Choose your country.".into());
    } else if !sold {
        errors.insert("country".into(), "We don't deliver to that country yet.".into());
    }

    if known && needs_region(address.country) && address.region.trim().is_empty() {
        errors.insert("region".into(), "Enter your state or province.".into());
    }

    let has_codes = !matches!(address.country, "HK" | "AE" | "IE" | "PA" | "BO" | "QA");
    if known && has_codes && address.postal_code.trim().is_empty() {
        errors.insert("postal_code".into(), "Enter your postal code.".into());
    } else if known && !postal_code_is_valid(address.country, address.postal_code) {
        errors.insert(
            "postal_code".into(),
            "That postal code doesn't look right for your country.".into(),
        );
    }

    let digits = address.phone.chars().filter(char::is_ascii_digit).count();
    let dialable = address
        .phone
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')' | '.'));
    if !address.phone.is_empty() && (!(7..=15).contains(&digits) || !dialable) {
        errors.insert("phone".into(), "Enter a phone number with its area code.".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(country: &str, region: &str, postal_code: &str) -> Errors {
        let mut errors = Errors::new();
        let address = Address {
            name: "Ada Lovelace",
            phone: "+1 (555) 010-9999",
            country,
            region,
            city: "Springfield",
            postal_code,
            line1: "1 Main St",
        };
        validate(&address, &[], &mut errors);

        errors
    }

    #[test]
    fn addresses_are_checked_by_country() {
        assert!(check("US", "IL", "62704").is_empty());
        assert!(check("US", "IL", "62704-1234").is_empty());
        assert!(check("US", "", "62704").contains_key("region"));
        assert!(check("US", "IL", "6270").contains_key("postal_code"));
        assert!(check("CA", "ON", "K1A 0B1").is_empty());
        assert!(check("CA", "ON", "12345").contains_key("postal_code"));
        assert!(check("ES", "", "28013").is_empty());
        assert!(check("IE", "", "").is_empty());
        assert!(check("XX", "", "1").contains_key("country"));
    }

    #[test]
    fn a_shop_can_limit_where_it_delivers() {
        let mut errors = Errors::new();
        let address = Address {
            name: "A",
            phone: "",
            country: "FR",
            region: "",
            city: "Paris",
            postal_code: "75001",
            line1: "1 Rue",
        };
        validate(&address, &["ES".to_owned()], &mut errors);

        assert!(errors.contains_key("country"));
    }
}
