//! Who speaks which language. Kokoro has speakers for a few besides English,
//! and with the right sounds two of them read more languages clearly (each was
//! judged by two speech recognisers against that language's own voice). The
//! others have a small voice of their own (Piper's), about 65 MB, fetched when
//! something is first read in that language.

use crate::speak::voice_dir;
use std::path::PathBuf;

const HE: &str = "im_nicola:0.5,em_alex:0.5";
const SHE: &str = "if_sara";
/// (language, Kokoro's woman, Kokoro's man, how espeak-ng calls the language)
const KOKORO: &[(&str, &str, &str, &str)] = &[
    ("es", "ef_dora", "em_alex", "es"), ("fr", "ff_siwis", "ff_siwis", "fr-fr"), ("it", "if_sara", "im_nicola", "it"),
    ("pt", "pf_dora", "pm_alex", "pt-br"), ("hi", "hf_alpha", "hm_omega", "hi"),
    ("hr", SHE, HE, "hr"), ("nl", SHE, HE, "nl"), ("ro", SHE, HE, "ro"), ("ca", SHE, HE, "ca"), ("id", SHE, HE, "id"),
    ("bg", SHE, HE, "bg"), ("fa", SHE, HE, "fa"),
];
/// Those Kokoro reads well enough until their own voice is here.
const MEANWHILE: &[&str] = &["de", "pl", "cs", "sk", "sl", "no", "fi", "hu", "tr", "ru"];

const BASE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/";
/// (language, archive, its size, its sha256)
const OWN: &[(&str, &str, u64, &str)] = &[
    ("de", "vits-piper-de_DE-thorsten-medium", 67_214_254, "50487d9c95fdf2191f31d2588569381063ba1591dcd4c7d4bdd30f12b2191714"),
    ("pl", "vits-piper-pl_PL-gosia-medium", 67_211_182, "75bd34dcbdc4dd98d763954756b4b34b4208100497c836381542e4d73dcefa9c"),
    ("cs", "vits-piper-cs_CZ-jirka-medium", 67_212_775, "321aafd83dd89b3d5b2c36c5898e0710d4f472f3c191cb7f73901a89b7f8539f"),
    ("sk", "vits-piper-sk_SK-lili-medium", 67_183_092, "a00dfbca5d34733862a59d9e309f4e94a92fccc9337c2b124de9a241b604fc0d"),
    ("sl", "vits-piper-sl_SI-artur-medium", 67_025_668, "df805f31c4513864edebf7e287cf0b54d72788fc661ed73f88dc4e5aabc5efd5"),
    ("sv", "vits-piper-sv_SE-nst-medium", 67_144_884, "5aed0f5ab75135fc3ba6a4f3567e171d72df753305b08a01ca42f79411587f67"),
    ("da", "vits-piper-da_DK-talesyntese-medium", 67_185_257, "f2e2cbcdb2b21e76f93635b35105d07b37997ace434d7289d04b689a97c19bd0"),
    ("no", "vits-piper-no_NO-talesyntese-medium", 67_194_829, "dcb7c36b7222e290cca1fd4cdecb474e7fd651dc5b0d3d42c33d416a8e62018b"),
    ("fi", "vits-piper-fi_FI-harri-medium", 67_205_198, "a7fd608e73983c366a5e0bcd13382e6529a6749f67efc406b5a7f9021e3a8b1d"),
    ("hu", "vits-piper-hu_HU-anna-medium", 67_167_701, "c67b13e57b71eca19098fe499afc35ebce8f63a0b524017c786af2025821216a"),
    ("tr", "vits-piper-tr_TR-fettah-medium", 67_174_342, "314a9910616fb17be882c77f0bcf76796a1914d4d606f3c984f9094cb9abf1e5"),
    ("vi", "vits-piper-vi_VN-vais1000-medium", 67_154_040, "fa1367710767d36ed5cf13b4a449e20c35ffd12791c2e47c2e64142bfa55551a"),
    ("ru", "vits-piper-ru_RU-dmitri-medium", 67_188_551, "c86d0803737de13d441923ff3b3f309482fab8d7af3ec85949942809eb9a3660"),
    ("uk", "vits-piper-uk_UA-ukrainian_tts-medium", 80_355_083, "92be6ff21ebb1cbcc0c71121a6437db8d060cee5785287aaa6a19a2548f59c03"),
    ("el", "vits-piper-el_GR-rapunzelina-low", 67_105_521, "bb868070a9ba0d7220b3d7c9291a998c2f60accdb73525bd63b8751b86dd4839"),
    ("ar", "vits-piper-ar_JO-kareem-medium", 67_177_830, "9ebbcea30e0fbd588f7b2cb45ee897d6aeb1bf5791cbc037a7b5a3f641e3dbce"),
    ("zh", "vits-piper-zh_CN-huayan-medium", 67_255_926, "dbdfec42b91d9cee31cce9ff4b3e9c305eb6fbf60546d071f7e46273554cce6b"),
];

/// The speaker Kokoro has for `lang`, a man's voice if `chosen` is one's,
/// and the language as it wants it.
pub(crate) fn kokoro(lang: &str, chosen: &str) -> Option<(&'static str, &'static str)> {
    let man = chosen.as_bytes().get(1) == Some(&b'm');
    // (who reads Croatian reads Serbian and Bosnian; Cyrillic comes as Latin letters)
    let lang = if lang == "sr" { "hr" } else { lang };
    KOKORO.iter().find(|k| k.0 == lang).map(|k| (if man { k.2 } else { k.1 }, k.3))
}

/// The same for a language whose own voice isn't here (yet).
pub(crate) fn meanwhile(lang: &str, chosen: &str) -> Option<(&'static str, &'static str)> {
    let code = MEANWHILE.iter().find(|l| **l == lang)?;
    Some((if chosen.as_bytes().get(1) == Some(&b'm') { HE } else { SHE }, if *code == "no" { "nb" } else { code }))
}

/// A language's own voice.
#[derive(Clone, Copy)]
pub(crate) struct Own {
    pub lang: &'static str,
    archive: &'static str,
    pub size: u64,
    pub sha: &'static str,
}

impl Own {
    pub fn of(lang: &str) -> Option<Own> {
        OWN.iter().find(|o| o.0 == lang).map(|&(lang, archive, size, sha)| Own { lang, archive, size, sha })
    }

    pub fn dir(&self) -> PathBuf {
        voice_dir().join("languages").join(self.lang)
    }

    /// What is kept of the archive, the model first.
    pub fn files(&self) -> [String; 2] {
        let n = self.archive.trim_start_matches("vits-piper-");
        [format!("{n}.onnx"), format!("{n}.onnx.json")]
    }

    pub fn model(&self) -> PathBuf {
        self.dir().join(&self.files()[0])
    }

    pub fn here(&self) -> bool {
        self.files().iter().all(|f| self.dir().join(f).exists())
    }

    pub fn url(&self) -> String {
        format!("{BASE}{}.tar.bz2", self.archive)
    }
}

/// Has a language one voice only, whoever is speaking?
pub fn one_voice(lang: &str) -> bool {
    KOKORO.iter().find(|k| k.0 == lang).is_none_or(|k| k.1 == k.2) && lang != "en"
}

/// How espeak-ng calls a language.
pub(crate) fn espeak(lang: &str) -> &str {
    match lang { "en" => "en-us", "no" => "nb", "zh" => "cmn", o => o }
}

/// The language someone means by "German", "deutsch" or "de".
pub fn called(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    KOKORO.iter().map(|k| k.0).chain(OWN.iter().map(|o| o.0)).chain(["en", "sr"])
        .find(|c| *c == n || crate::tongue::name(c).to_lowercase() == n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_speaks_what() {
        assert_eq!(kokoro("es", "am_michael:0.6,am_fenrir:0.4"), Some(("em_alex", "es")));
        assert_eq!((kokoro("it", "af_heart"), kokoro("de", "af_heart")), (Some(("if_sara", "it")), None));
        let de = Own::of("de").unwrap();
        assert!(de.url().ends_with("/vits-piper-de_DE-thorsten-medium.tar.bz2") && de.files()[1] == "de_DE-thorsten-medium.onnx.json");
        assert_eq!(kokoro("sr", "am_michael"), Some((HE, "hr")));
        assert!(MEANWHILE.iter().all(|l| Own::of(l).is_some()) && meanwhile("da", "").is_none());
        assert_eq!((called("German"), called("hr"), called("Klingon")), (Some("de"), Some("hr"), None));
        // every language that is told apart and has no voice is known to have none
        for l in ["ja", "ko"] {
            assert!(kokoro(l, "").is_none() && Own::of(l).is_none());
        }
        assert!(OWN.iter().all(|o| o.3.len() == 64 && KOKORO.iter().all(|k| k.0 != o.0)));
    }
}
