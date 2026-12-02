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

  (def text-types
    |"application/json" "application/xml" "application/javascript"
     "application/x-www-form-urlencoded"|)
  (def text-charsets |"utf-8" "us-ascii"|)

  (defn strip-quotes [s]
    "S without the double quotes around it, when it has them."
    (if (and (>= (length s) 2) (string/starts-with? s "\"")
             (string/ends-with? s "\""))
      (slice s 1 (dec (length s)))
      s))

  (defn parse [content-type]
    "The media type and charset a Content-Type value names, as {:type
     :charset}. Both are lowercase, the charset loses its quotes, and either
     is nil when the value does not name it."
    (if (nil? content-type)
      {:type nil :charset nil}
      (let [parts (string/split (string/lowercase content-type) ";")]
        (def @charset nil)
        (each param in (rest parts)
          (let [eq (string/find param "=")]
            (when (and eq (= (string/trim (slice param 0 eq)) "charset"))
              (assign
                charset
                (strip-quotes (string/trim (slice param (inc eq))))))))
        {:type (string/trim (first parts)) :charset charset})))

  (defn text? [type]
    "True when the lowercase media type TYPE holds text: text/*, JSON, XML,
     JavaScript, a form, or a type with a +json or +xml suffix."
    (and type
         (or (string/starts-with? type "text/") (text-types type)
             (string/ends-with? type "+json") (string/ends-with? type "+xml"))))

  (defn text [message]
    "The body of MESSAGE, a request or a response, as a string decoded by its
     Content-Type; nil when it has no body. The string is a view of the
     body's bytes, not a copy. A type that text? refuses, or no type,
     signals :http-error :not-text. A charset other than utf-8 or us-ascii
     signals :http-error :unsupported-charset, and bytes that are not UTF-8
     raise :encoding-error."
    (let [body message:body]
      (when body
        (let* [content-type (get message:headers :content-type)
               media (parse content-type)]
          (unless (text? media:type)
            (error {:error :http-error
                    :reason :not-text
                    :content-type content-type
                    :message (string "http:text: the body's Content-Type is "
                                     content-type ", not text")}))
          (unless (or (nil? media:charset) (text-charsets media:charset))
            (error {:error :http-error
                    :reason :unsupported-charset
                    :charset media:charset
                    :message (string "http:text: no decoder for charset "
                                     media:charset)}))
          (string body)))))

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
