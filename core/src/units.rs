//! `10 km in miles`, `72 f to c`, `100 usd in bdt`: answers while typing, next to the calculator.
use std::collections::HashMap;

/// Kind, names, and how much of the first of its kind one of them is.
const UNITS: &[(&str, &[&str], f64)] = &[
    ("m", &["m", "meter", "meters", "metre", "metres"], 1.0),
    ("m", &["km", "kilometer", "kilometers", "kilometre", "kilometres"], 1000.0),
    ("m", &["cm", "centimeter", "centimeters", "centimetre", "centimetres"], 0.01),
    ("m", &["mm", "millimeter", "millimeters", "millimetre", "millimetres"], 0.001),
    ("m", &["mi", "mile", "miles"], 1609.344),
    ("m", &["yd", "yard", "yards"], 0.9144),
    ("m", &["ft", "foot", "feet"], 0.3048),
    ("m", &["inch", "inches", "\""], 0.0254),
    ("g", &["g", "gram", "grams"], 1.0),
    ("g", &["kg", "kilo", "kilos", "kilogram", "kilograms"], 1000.0),
    ("g", &["mg", "milligram", "milligrams"], 0.001),
    ("g", &["lb", "lbs", "pound", "pounds"], 453.59237),
    ("g", &["oz", "ounce", "ounces"], 28.349523125),
    ("g", &["ton", "tons", "tonne", "tonnes"], 1e6),
    ("l", &["l", "liter", "liters", "litre", "litres"], 1.0),
    ("l", &["ml", "milliliter", "milliliters", "millilitre", "millilitres"], 0.001),
    ("l", &["gal", "gallon", "gallons"], 3.785411784),
    ("l", &["cup", "cups"], 0.2365882365),
    ("a", &["m2", "sqm"], 1.0),
    ("a", &["km2", "sqkm"], 1e6),
    ("a", &["ft2", "sqft"], 0.09290304),
    ("a", &["acre", "acres"], 4046.8564224),
    ("a", &["hectare", "hectares", "ha"], 1e4),
    // As they are counted in most of Bangladesh.
    ("a", &["katha"], 66.8902),
    ("a", &["bigha"], 1337.803776),
    ("a", &["decimal", "shotok", "shotangsho"], 40.468564224),
    ("v", &["m/s", "mps"], 1.0),
    ("v", &["km/h", "kmh", "kph"], 1.0 / 3.6),
    ("v", &["mph"], 0.44704),
    ("s", &["s", "sec", "second", "seconds"], 1.0),
    ("s", &["min", "minute", "minutes"], 60.0),
    ("s", &["h", "hour", "hours"], 3600.0),
    ("s", &["day", "days"], 86400.0),
    ("s", &["week", "weeks"], 604800.0),
    ("s", &["year", "years"], 31_557_600.0),
    // As Windows counts them.
    ("b", &["byte", "bytes"], 1.0),
    ("b", &["kb"], 1024.0),
    ("b", &["mb"], 1048576.0),
    ("b", &["gb"], 1073741824.0),
    ("b", &["tb"], 1099511627776.0),
    ("b", &["bit", "bits"], 0.125),
];
/// What people call them besides their code.
const MONEY: &[(&str, &str)] = &[
    ("taka", "BDT"),
    ("tk", "BDT"),
    ("৳", "BDT"),
    ("dollar", "USD"),
    ("dollars", "USD"),
    ("$", "USD"),
    ("euro", "EUR"),
    ("euros", "EUR"),
    ("€", "EUR"),
    ("rupee", "INR"),
    ("rupees", "INR"),
    ("₹", "INR"),
    ("yen", "JPY"),
    ("¥", "JPY"),
    ("£", "GBP"),
    ("riyal", "SAR"),
    ("dirham", "AED"),
    ("ringgit", "MYR"),
    ("yuan", "CNY"),
];
/// Codes that are worth asking for before the rates are here.
const CODES: &str =
    "BDT USD EUR GBP INR JPY CNY SAR AED MYR SGD AUD CAD CHF PKR LKR NPR THB KRW TRY RUB BRL ZAR NZD SEK NOK DKK PLN CZK HUF RON UAH ILS EGP KWD QAR OMR BHD IDR PHP VND HKD TWD MXN NGN KES";

/// How much of each currency one US dollar is, and when that was asked.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Rates {
    pub at: i64,
    pub of: HashMap<String, f64>,
}
impl Rates {
    /// They are written once a day.
    pub fn old(&self, now: i64) -> bool {
        self.of.is_empty() || !(0..12 * 3600).contains(&(now - self.at))
    }
    /// The answer of open.er-api.com.
    pub fn read(json: &str, now: i64) -> Option<Rates> {
        #[derive(serde::Deserialize)]
        struct Answer {
            rates: HashMap<String, f64>,
        }
        let mut of = serde_json::from_str::<Answer>(json).ok()?.rates;
        of.retain(|_, v| v.is_finite() && *v > 0.0);
        of.contains_key("USD").then_some(Rates { at: now, of })
    }
}

#[derive(Debug, PartialEq)]
pub enum Answer {
    /// The result as a number, and how it is read.
    Is(f64, String),
    /// It is about money, and the rates are not here.
    NeedsRates,
}

/// `10km`, `$5` → the number and the unit.
fn apart(s: &str) -> Option<(f64, String)> {
    let s = s.trim();
    let number = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | ' ');
    let (n, unit) = match s.find(number).filter(|i| *i > 0) {
        // A sign in front: `$5`.
        Some(at) if s[..at].chars().all(|c| !c.is_alphanumeric()) => (&s[at..], &s[..at]),
        _ => s.split_at(s.find(|c| !number(c)).unwrap_or(s.len())),
    };
    let n = n.trim().replace([',', ' '], "").parse::<f64>().ok()?;
    Some((n, unit.trim().trim_start_matches('°').to_string()))
}
fn code(name: &str, rates: &Rates) -> Option<String> {
    let up = name.to_uppercase();
    let known = up.len() == 3 && (rates.of.contains_key(&up) || CODES.split(' ').any(|c| c == up));
    known.then_some(up).or_else(|| MONEY.iter().find(|m| m.0 == name).map(|m| m.1.to_string()))
}
/// As exact as it is of use.
fn round(v: f64, money: bool) -> f64 {
    let digits = if money && v.abs() >= 1.0 { 2 } else { (5 - v.abs().max(1e-9).log10().floor() as i32).clamp(0, 10) };
    let k = 10f64.powi(digits);
    (v * k).round() / k
}
pub fn convert(text: &str, rates: &Rates) -> Option<Answer> {
    let t = text.trim().trim_end_matches('=').to_lowercase();
    // From behind, because of `5 in in cm`.
    let (left, to) = [" to ", " in ", " as ", " into "].iter().filter_map(|w| t.rfind(w).map(|i| (i, w.len()))).max().map(|(i, n)| (&t[..i], t[i + n..].trim()))?;
    let (n, from) = apart(left)?;
    let to = to.trim_start_matches('°');
    if from.is_empty() || to.is_empty() {
        return None;
    }
    let heat = |u: &str| match u {
        "c" | "celsius" => Some('C'),
        "f" | "fahrenheit" => Some('F'),
        "k" | "kelvin" => Some('K'),
        _ => None,
    };
    if let (Some(a), Some(b)) = (heat(&from), heat(to)) {
        let c = match a {
            'F' => (n - 32.0) / 1.8,
            'K' => n - 273.15,
            _ => n,
        };
        let v = match b {
            'F' => c * 1.8 + 32.0,
            'K' => c + 273.15,
            _ => c,
        };
        return Some(Answer::Is(round(v, false), if b == 'K' { "K".into() } else { format!("°{b}") }));
    }
    let unit = |u: &str| UNITS.iter().find(|x| x.1.contains(&u) || u == "in" && x.1[0] == "inch");
    if let (Some(a), Some(b)) = (unit(&from), unit(to)) {
        return (a.0 == b.0).then(|| Answer::Is(round(n * a.2 / b.2, false), to.to_string()));
    }
    let (a, b) = (code(&from, rates)?, code(to, rates)?);
    match (rates.of.get(&a), rates.of.get(&b)) {
        (Some(x), Some(y)) => Some(Answer::Is(round(n / x * y, true), b)),
        _ if rates.of.is_empty() => Some(Answer::NeedsRates),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn is(text: &str) -> String {
        let rates = Rates::read(r#"{"result":"success","rates":{"USD":1,"BDT":122.5,"EUR":0.85,"XXX":0}}"#, 5).unwrap();
        match convert(text, &rates) {
            Some(Answer::Is(v, u)) => format!("{} {u}", crate::calc::show(v)),
            a => format!("{a:?}"),
        }
    }
    #[test]
    fn converts() {
        assert_eq!(is("10 km in miles"), "6.21371 miles");
        assert_eq!(is("10km to mi"), "6.21371 mi");
        assert_eq!(is("5 in in cm"), "12.7 cm");
        assert_eq!(is("5 ft to cm"), "152.4 cm");
        assert_eq!(is("72 f to c"), "22.2222 °C");
        assert_eq!(is("-40°c in f"), "-40 °F");
        assert_eq!(is("2 gb in mb"), "2048 mb");
        assert_eq!(is("1 bigha to katha"), "20 katha");
        assert_eq!(is("1,500 m in km"), "1.5 km");
        assert_eq!(is("100 usd in bdt"), "12250 BDT");
        assert_eq!(is("$100 to taka"), "12250 BDT");
        assert_eq!(is("1 tk in usd"), "0.00816327 USD");
    }
    #[test]
    fn leaves_everything_else_alone() {
        for t in ["10 km in kg", "how to cook rice", "to", "5 in", "meet at 5 in dhaka", "10 xxx in usd", "", " in ", "2+2", "music to sleep to", "5 to 10"] {
            assert_eq!(is(t), "None", "{t}");
        }
        assert_eq!(convert("5 usd in bdt", &Rates::default()), Some(Answer::NeedsRates));
    }
    #[test]
    fn rates_grow_old() {
        let r = Rates { at: 1000, of: HashMap::from([("USD".into(), 1.0)]) };
        assert!(!r.old(2000) && r.old(1000 + 12 * 3600) && r.old(0) && Rates::default().old(0));
        assert!(Rates::read("<html>", 0).is_none());
    }
}
