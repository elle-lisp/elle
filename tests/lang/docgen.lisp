(elle/epoch 22)
; audited: 2026-11-30
; Docgen reads a doc comment line as a comment in the first column, whatever the length of its run of ;.
; demos/docgen/README.md
;
; The counter-factual: a reader that took ;; for the comment reads no text from
; a ; line or a ;;; line, and the stdlib and library pages lose their prose.

(def site
  {:html-escape identity :format-inline identity :github-base "" :stdlib-path ""})
(def profiles ((import "../../demos/docgen/lib/profiles") site))
(def doc profiles:doc-comment)

(each line in ["; text" ";; text" ";;; text" ";;;;;;;; text"]
  (assert (= (doc line) "text") (string line " is a doc comment line")))
(assert (= (doc "## text") "text") "## is a doc comment line before epoch 22")
(assert (nil? (doc "# text")) "# is no doc comment line before epoch 22")
(assert (nil? (doc "  ; text")) "an indented comment is no doc comment line")
(assert (nil? (doc "(defn f [] 1)")) "code is no doc comment line")
