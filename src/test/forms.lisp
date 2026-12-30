(elle/epoch 22)
; audited: 2026-12-30
;; elle test — a file's forms as data, the label scavenged from the first
;; assert message among them, and the text that names a form.
;; docs/test-corpus.md
;;
;; A fragment of one module (see store.lisp).

; ── label: scavenge the first assert message from a form's syntax ────
; `scan-msg` reads one form, and `scan-children` the first message among a
; list of forms. Each calls the other. A form with no datum is a syntax object,
; which `list?` would convert whole, so the type decides, and it gives no
; message.
(def [scan-msg scan-children]
  (letrec [scan-msg (fn [x]
                      (if (= (type-of x) :list)
                        (if (and (>= (length x) 3) (= (first x) (quote assert))
                                 (string? (get x 2)))
                          (get x 2)
                          (scan-children x))
                        nil))
           scan-children (fn [xs]
                           (if (empty? xs)
                             nil
                             (let [m (scan-msg (first xs))]
                               (if m m (scan-children (rest xs))))))]
    [scan-msg scan-children]))

; The (elle/epoch N) declaration is file metadata, not a test — drop it.
(defn epoch-form? [f]
  (and (list? f) (> (length f) 0) (= (first f) (quote elle/epoch))))

; A form as data, or the syntax object itself when it has no datum: a struct
; template that splices holds an odd count of forms.
(defn form-of [stx]
  (let [[ok? d] (protect (syntax/->datum stx))]
    (if ok? d stx)))

(defn test-forms [src name]
  "The forms of SRC, less its epoch declaration. A file read-all refuses is
   read as syntax, which drops the declaration itself. Only then, because the
   two reads differ in the forms they find, and the forms decide a file's
   path."
  (let [[ok? forms] (protect (read-all src))]
    (if ok?
      (filter (fn [f] (not (epoch-form? f))) forms)
      (map form-of (compile/read-forms src name)))))

(defn form-text [src name]
  "The text that names SRC in the store: its one form as syntax, written out,
   or the whole of SRC when it holds several forms or does not read."
  (let [[ok? forms] (protect (compile/read-forms src name))]
    (if (and ok? (= (length forms) 1)) (syntax/->string (first forms)) src)))
