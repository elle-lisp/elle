(elle/epoch 22)
; audited: 2026-12-24
; Each library that builds a stored key, a path or a document from a caller's text writes that text as it is.
; docs/strings.md
;
; The trap: `string` puts a joiner beside a value that starts with a mark, and
; a path or a stored key then holds a character nobody sent. The value here
; joins the text on both sides of it: U+0301 joins what stands before it, and
; U+0600 what stands after. Each answer is one literal, because an answer
; built by string/fuse would agree with a writer that lost the value.
; tests/lang/foreign-wire.lisp holds the writers of a connection.

(def odd "\u{301}a\u{600}")

; ── std/gun ───────────────────────────────────────────────────────────

(def state ((import "std/gun/state")))
(def value ((import "std/gun/value")))
(def graph ((import "std/gun/graph") :state state :value value :ham nil))

(assert (= (value:encode odd) "s:\u{301}a\u{600}") "gun: a string's encoding")
(assert (= (value:encode (value:link odd)) "l:\u{301}a\u{600}")
        "gun: a link's encoding")
(each v in [odd (value:link odd)]
  (assert (%identical? (type-of (value:decode (value:encode v))) (type-of v))
          "gun: an encoding decodes to its kind")
  (assert (= (value:decode (value:encode v)) v) "gun: and to its value"))
(assert (= (graph:child-soul "p\u{600}" odd) "p\u{600}/\u{301}a\u{600}")
        "gun: a derived soul")

(let* [hashes @{}
       redis {:hgetall (fn [key] (get hashes key {}))
              :hmset (fn [key & args] (put hashes key (apply struct args)))}
       stores ((import "std/gun/store") :state state :value value :redis redis)
       s (stores:redis-store :prefix "g\u{600}")
       fields {"plain" [5 odd] "signed" [5 odd (bytes 1 2)]}]
  (s:write odd fields)
  (assert (= (->array (keys hashes)) ["g\u{600}:\u{301}a\u{600}"])
          "gun: the key of a node in Redis")
  (assert (= (get (first (values hashes)) "plain") "5 s:\u{301}a\u{600}")
          "gun: a stored field")
  (assert (= (s:read odd) fields) "gun: the store reads its fields back"))

; ── std/rdf and std/svg ───────────────────────────────────────────────

(let [rdf ((import "std/rdf/elle"))]
  (assert (= (rdf:lit odd) "\"\u{301}a\u{600}\"") "rdf: a literal")
  (assert (= (rdf:elle-iri "fn" odd) "<urn:elle:fn:\u{301}a\u{600}>")
          "rdf: an IRI"))

(with-temp-dir dir
  (let* [file (path/join dir "a.rs")
         syn {:parse-file (fn [_] nil)
              :items (fn [_] [:item])
              :item-kind (fn [_] :use)
              :to-string (fn [_] odd)
              :visibility (fn [_] :private)}
         rdf ((import "std/rdf/rust") syn)]
    (spit file "")
    (assert (= (rdf:lit odd) "\"\u{301}a\u{600}\"") "rdf: a Rust literal")
    (assert (= (rdf:rust-iri "fn" odd) "<urn:rust:fn:\u{301}a\u{600}>")
            "rdf: a Rust IRI")
    (assert (string/contains? (rdf:file file) ":\u{301}a\u{600}> ")
            "rdf: the IRI of a use")))

(let [svg ((import "std/svg"))]
  (assert (= (svg:emit (svg:element :text {:id odd} [odd odd]))
             (string/fuse "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                          "<text id=\"\u{301}a\u{600}\">"
                          "\u{301}a\u{600}\u{301}a\u{600}</text>"))
          "svg: an attribute and text"))

; ── std/glob ──────────────────────────────────────────────────────────

(with-temp-dir dir
  (let* [glob ((import "std/glob"))
         sub (string/fuse dir "/" odd)
         file (string/fuse sub "/" odd)]
    (file/mkdir sub)
    (spit file "found")
    (each pattern in ["/\u{301}a\u{600}/*" "/*/\u{301}a\u{600}"
                      "/\u{301}a\u{600}/\u{301}*"]
      (assert (= (freeze (glob:glob (string/fuse dir pattern))) [file])
              (string "glob: the path of the file, by " pattern)))))

(println "foreign-text: ok")
