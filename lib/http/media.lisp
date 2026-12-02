(elle/epoch 22)
; audited: 2026-12-02
;; A Content-Type's media type and charset, and a message body decoded to text by them.
;; docs/stdlib/http/overview.md
;;
;; Loaded via:
;;   (def media ((import "std/http/media")))
;;
;; Exports: {:parse :text? :text :test}

(fn []

  (defn parse [content-type]
    "Stub."
    nil)

  (defn text? [type]
    "Stub."
    false)

  (defn text [message]
    "Stub."
    nil)

  ;; ── Tests ─────────────────────────────────────────────────────────────

  (defn run-tests []
    "Sanity checks on parsing a Content-Type and naming a text type."
    (assert (= (parse "image/png") {:type "image/png" :charset nil})
            "parse: a bare media type")
    (assert (= (parse "Text/HTML; Charset=\"UTF-8\"")
               {:type "text/html" :charset "utf-8"})
            "parse: case folds, and the charset loses its quotes")
    (assert (= (parse "text/plain ;format=flowed; charset=us-ascii ")
               {:type "text/plain" :charset "us-ascii"})
            "parse: the charset among other parameters, spaces trimmed")
    (assert (= (parse nil) {:type nil :charset nil}) "parse: no Content-Type")
    (each type in ["text/plain" "text/csv" "application/json"
                   "application/problem+json" "application/xml" "image/svg+xml"
                   "application/javascript" "application/x-www-form-urlencoded"]
      (assert (text? type) (string type " is text")))
    (each type in ["image/png" "application/octet-stream" "audio/ogg"
                   "application/pdf" "application/zip" nil]
      (assert (not (text? type)) (string type " is not text")))
    true)

  {:parse parse :text? text? :text text :test run-tests})
