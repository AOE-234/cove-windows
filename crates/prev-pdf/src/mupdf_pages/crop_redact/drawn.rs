//! What pages draw, found by reading what they are made of rather than what
//! their resource lists name. Pages often share one list, and it goes on
//! naming a picture that a redaction has replaced on the only page showing it.
//!
//! Taking a word inside a string for a name only keeps more. A form without a
//! list of its own borrows another's, so what it names counts in every list.

use super::*;

const BY_NAME: [&str; 2] = ["XObject", "Properties"];

pub(super) struct Drawn {
    enter_pages: bool,
    stack: Vec<PdfObject>,
    seen: HashSet<i32>,
    lists: Vec<PdfObject>,
    borrowed: HashSet<Vec<u8>>,
    pub named: HashSet<i32>,
}

fn names(content: &[u8]) -> HashSet<Vec<u8>> {
    let mut found = HashSet::new();
    for word in content.split(|byte| *byte == b'/').skip(1) {
        let ends = |byte: &u8| b"\0\t\n\x0c\r ()<>[]{}%".contains(byte);
        let raw = &word[..word.iter().position(ends).unwrap_or(word.len())];
        let mut name = Vec::new();
        let mut at = 0;
        while at < raw.len() {
            let coded = raw.get(at + 1..at + 3).filter(|_| raw[at] == b'#');
            let byte = coded
                .and_then(|code| str::from_utf8(code).ok())
                .and_then(|code| u8::from_str_radix(code, 16).ok());
            name.push(byte.unwrap_or(raw[at]));
            at += if byte.is_some() { 3 } else { 1 };
        }
        if !name.is_empty() && !name.contains(&0) {
            found.insert(name);
        }
    }
    found
}

fn entries(list: &PdfObject, name: &[u8]) -> Result<Vec<PdfObject>> {
    let mut found = Vec::new();
    for part in BY_NAME {
        if let Some(part) = dict(list, part)? {
            found.extend(part.get_dict(name)?);
        }
    }
    Ok(found)
}

impl Drawn {
    fn new(enter_pages: bool) -> Self {
        Self {
            enter_pages,
            stack: Vec::new(),
            seen: HashSet::new(),
            lists: Vec::new(),
            borrowed: HashSet::new(),
            named: HashSet::new(),
        }
    }

    /// What `page` draws, whichever other pages draw it too.
    pub fn on(page: &PdfObject) -> Result<HashSet<i32>> {
        let mut drawn = Self::new(false);
        drawn.holder(page, page)?;
        if let Some(list) = page.get_dict_inheritable("Resources")? {
            drawn.list(list)?;
        }
        drawn.follow()?;
        Ok(drawn.named)
    }

    /// Everything in use in `document`. Entries of a resource list count only
    /// when something that uses the list names them.
    pub fn anywhere(document: &PdfDocument) -> Result<HashSet<i32>> {
        let mut drawn = Self::new(true);
        drawn.stack.push(document.trailer()?);
        drawn.follow()?;
        Ok(drawn.seen)
    }

    fn follow(&mut self) -> Result<()> {
        loop {
            while let Some(value) = self.stack.pop() {
                self.step(value)?;
            }
            for list in &self.lists {
                for name in &self.borrowed {
                    for entry in entries(list, name)? {
                        if !self.seen.contains(&number(&entry)) {
                            self.named.insert(number(&entry));
                            self.stack.push(entry);
                        }
                    }
                }
            }
            if self.stack.is_empty() {
                return Ok(());
            }
        }
    }

    fn step(&mut self, value: PdfObject) -> Result<()> {
        let object = if value.is_indirect()? {
            if number(&value) <= 0 || !self.seen.insert(number(&value)) {
                return Ok(());
            }
            let Some(object) = value.resolve()? else {
                return Ok(());
            };
            if !self.enter_pages && is_page_node(&object)? {
                return Ok(());
            }
            self.holder(&value, &object)?;
            object
        } else {
            value
        };
        if object.is_array()? {
            for index in 0..object.len()? {
                self.stack.extend(object.get_array(index as i32)?);
            }
        } else if object.is_dict()? {
            for (key, value) in dict_entries(&object)? {
                match value {
                    Some(list) if key == b"Resources" || key == b"DR" => self.list(list)?,
                    Some(value) => self.stack.push(value),
                    None => {}
                }
            }
        }
        Ok(())
    }

    fn list(&mut self, list: PdfObject) -> Result<()> {
        if number(&list) > 0 && !self.seen.insert(number(&list)) || !list.is_dict()? {
            return Ok(());
        }
        for (part, value) in dict_entries(&list)? {
            if !BY_NAME.iter().any(|name| part == name.as_bytes()) {
                self.stack.extend(value);
            }
        }
        self.lists.push(list);
        Ok(())
    }

    fn holder(&mut self, reference: &PdfObject, object: &PdfObject) -> Result<()> {
        let mut streams = Vec::new();
        let page = name(object, "Type").as_deref() == Some(b"Page");
        if page {
            if let Some(contents) = object.get_dict("Contents")? {
                if contents.is_array()? {
                    for index in 0..contents.len()? {
                        streams.extend(contents.get_array(index as i32)?);
                    }
                } else {
                    streams.push(contents);
                }
            }
        } else if name(object, "Subtype").as_deref() == Some(b"Type3") {
            if let Some(letters) = dict(object, "CharProcs")? {
                let letters = dict_entries(&letters)?;
                streams.extend(letters.into_iter().filter_map(|(_, letter)| letter));
            }
        } else if name(object, "Subtype").as_deref() == Some(b"Form")
            || object.get_dict("PatternType")?.is_some()
        {
            streams.push(reference.try_clone()?);
        }
        let list = match object.get_dict_inheritable("Resources") {
            Ok(list) if page => list,
            _ => object.get_dict("Resources")?,
        };
        for stream in streams {
            for name in names(&stream.read_stream().unwrap_or_default()) {
                let own = match &list {
                    Some(list) => entries(list, &name)?,
                    None => Vec::new(),
                };
                if own.is_empty() && !page {
                    self.borrowed.insert(name);
                }
                self.named.extend(own.iter().map(number));
                self.stack.extend(own);
            }
        }
        Ok(())
    }
}
