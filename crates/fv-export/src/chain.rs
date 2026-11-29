//! A small helper for writing an FFmpeg filter graph one stream at a time. Most steps are plain filters in a row
//! (`push`); a few need several streams at once (splitting, blending), and those write their own labelled lines.

pub struct Chain {
    /// The finished lines of the graph (each is `[in]filters[out]`).
    pub parts: Vec<String>,
    /// The label of the stream we are at now (what the next step reads).
    pub label: String,
    /// Plain filters waiting to be written.
    pending: Vec<String>,
    prefix: String,
    counter: usize,
}

impl Chain {
    /// Start from the input stream `input` (such as `0:v`). Labels made later start with `prefix`.
    pub fn new(input: &str, prefix: &str) -> Self {
        Chain { parts: Vec::new(), label: input.to_owned(), pending: Vec::new(), prefix: prefix.to_owned(), counter: 0 }
    }

    /// Add a filter to the row.
    pub fn push(&mut self, filter: impl Into<String>) {
        self.pending.push(filter.into());
    }

    /// A new, unused label.
    pub fn fresh(&mut self) -> String {
        self.counter += 1;
        format!("{}_{}", self.prefix, self.counter)
    }

    /// Write the waiting filters as a line, so the current stream is a named one.
    pub fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let next = self.fresh();
        let line = format!("[{}]{}[{}]", self.label, self.pending.join(","), next);
        self.parts.push(line);
        self.pending.clear();
        self.label = next;
    }

    /// Finish: the current stream gets the name `out`. Returns all the lines.
    pub fn finish(mut self, out: &str) -> Vec<String> {
        if self.pending.is_empty() {
            self.parts.push(format!("[{}]null[{out}]", self.label));
        } else {
            let line = format!("[{}]{}[{out}]", self.label, self.pending.join(","));
            self.parts.push(line);
        }
        self.parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_filters_become_one_line() {
        let mut c = Chain::new("0:v", "a");
        c.push("scale=2:2");
        c.push("format=rgba");
        assert_eq!(c.finish("out"), ["[0:v]scale=2:2,format=rgba[out]"]);
    }

    #[test]
    fn flushing_names_the_stream_so_a_step_can_split_it() {
        let mut c = Chain::new("1:v", "v");
        c.push("fps=30");
        c.flush();
        assert_eq!(c.label, "v_1");
        let next = c.fresh();
        assert_eq!(next, "v_2");
        c.push("null");
        let lines = c.finish("end");
        assert_eq!(lines, ["[1:v]fps=30[v_1]", "[v_1]null[end]"]);
    }

    #[test]
    fn an_empty_chain_just_passes_the_stream_on() {
        assert_eq!(Chain::new("0:v", "z").finish("o"), ["[0:v]null[o]"]);
    }
}
