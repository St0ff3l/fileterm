//! Offline s2tw/tw2s chains from the renderer's opencc-js 1.3.1 preset.
//! See dictionaries/NOTICE for data provenance and redistribution terms.
use super::Document;
use gpui_kit::{Context, Window};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Default)]
struct Lexicon {
    next: HashMap<(usize, char), usize>,
    words: HashMap<usize, &'static str>,
}

impl Lexicon {
    fn load(groups: &[&'static str]) -> Self {
        let mut trie = Self::default();
        // Earlier dictionaries take precedence, including identity phrases.
        for &data in groups.iter().rev() {
            for pair in data.lines().flat_map(|line| line.split('|')) {
                let (key, value) = pair.split_once(' ').expect("OpenCC key and replacement");
                let mut node = 0;
                for c in key.chars() {
                    let id = trie.next.len() + 1;
                    node = *trie.next.entry((node, c)).or_insert(id);
                }
                trie.words.insert(node, value);
            }
        }
        trie
    }
    fn longest(&self, text: &str) -> Option<(usize, &'static str)> {
        let mut node = 0;
        let mut found = None;
        for (offset, c) in text.char_indices() {
            let Some(&child) = self.next.get(&(node, c)) else {
                break;
            };
            node = child;
            if let Some(&word) = self.words.get(&node) {
                found = Some((offset + c.len_utf8(), word));
            }
        }
        found
    }
    fn apply(&self, mut text: &str, out: &mut String) {
        while !text.is_empty() {
            if let Some((n, word)) = self.longest(text) {
                out.push_str(word);
                text = &text[n..];
            } else {
                let c = text.chars().next().unwrap();
                out.push(c);
                text = &text[c.len_utf8()..];
            }
        }
    }
}

struct Converter {
    segmentation: Lexicon,
    first: Lexicon,
    second: Lexicon,
}
impl Converter {
    fn get(to_traditional: bool) -> &'static Self {
        static TRADITIONAL: OnceLock<Converter> = OnceLock::new();
        static SIMPLIFIED: OnceLock<Converter> = OnceLock::new();
        const ST: &str = include_str!("dictionaries/STPhrases.dict");
        const TS: &str = include_str!("dictionaries/TSPhrases.dict");
        if to_traditional {
            TRADITIONAL.get_or_init(|| Self {
                segmentation: Lexicon::load(&[ST]),
                first: Lexicon::load(&[ST, include_str!("dictionaries/STCharacters.dict")]),
                second: Lexicon::load(&[include_str!("dictionaries/TWVariants.dict")]),
            })
        } else {
            SIMPLIFIED.get_or_init(|| Self {
                segmentation: Lexicon::load(&[TS]),
                first: Lexicon::load(&[
                    include_str!("dictionaries/TWVariantsRevPhrases.dict"),
                    include_str!("dictionaries/TWVariantsRev.dict"),
                ]),
                second: Lexicon::load(&[TS, include_str!("dictionaries/TSCharacters.dict")]),
            })
        }
    }
    fn convert(&self, s: &str) -> String {
        let mut result = String::with_capacity(s.len());
        let mut buffer = String::new();
        let mut convert = |segment: &str| {
            buffer.clear();
            self.first.apply(segment, &mut buffer);
            self.second.apply(&buffer, &mut result);
        };
        let mut start = 0;
        let mut i = 0;
        while i < s.len() {
            if let Some((n, _)) = self.segmentation.longest(&s[i..]) {
                if start < i {
                    convert(&s[start..i]);
                }
                convert(&s[i..i + n]);
                i += n;
                start = i;
            } else {
                i += s[i..].chars().next().unwrap().len_utf8();
            }
        }
        if start < s.len() {
            convert(&s[start..]);
        }
        result
    }
}

impl Document {
    pub(super) fn convert(&mut self, to_traditional: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable(cx) {
            return;
        }
        let state = self.input.read(cx);
        let prior = state.value();
        let mut range = state.selected_range();
        let selected = !range.is_empty();
        if !selected {
            range = 0..prior.len();
        }
        let Some(input) = prior
            .get(range.clone())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
        else {
            return;
        };
        let job = cx
            .background_executor()
            .spawn(async move { Converter::get(to_traditional).convert(&input) });
        self.loading = true;
        cx.notify();
        cx.spawn_in(w, async move |doc, cx| {
            let converted = job.await;
            let _ = doc.update_in(cx, |doc, w, cx| {
                doc.loading = false;
                if doc.editable(cx)
                    && doc.input.read(cx).value() == prior
                    && converted != prior[range.clone()]
                {
                    let selection = range.start..range.start + converted.len();
                    doc.input.update(cx, |input, cx| {
                        // The busy frame applied readonly. GPUI discards undo
                        // entries for programmatic replacements in that mode.
                        input.set_readonly(false, cx);
                        input.replace_ranges([(range, converted)], w, cx);
                        if selected {
                            input.set_selected_range(selection, cx);
                        }
                        input.focus(w, cx);
                    });
                    doc.changed(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::Converter;
    #[test]
    fn matches_both_opencc_js_presets_for_phrases_punctuation_and_supplementary_characters() {
        let simple =
            "汉字转换：发型、发展、干杯、干净、头发、里面、后面、软件，台风，鼠标 舞台。 㑇 😎 𠀀";
        let traditional =
            "漢字轉換：髮型、發展、乾杯、乾淨、頭髮、裡面、後面、軟件，颱風，鼠標 舞臺。 㑳 😎 𠀀";
        assert_eq!(Converter::get(true).convert(simple), traditional);
        assert_eq!(Converter::get(false).convert(traditional), simple);
        assert_eq!(
            Converter::get(false).convert("軟體\n臺灣，滑鼠 舞臺。"),
            "软体\n台湾，滑鼠 舞台。"
        );
        assert_eq!(Converter::get(true).convert(""), "");
    }
}
