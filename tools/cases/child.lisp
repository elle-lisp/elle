(elle/epoch 22)
; audited: 2026-12-02
; The case runner's child: runs a test file and its helper modules, each assertion read as syntax and printed as a case.
; tools/cases/overview.md
;
;   elle tools/cases/child.lisp FILE HELPERS
;
; HELPERS is the absolute path of leek's helpers module.

(def [file helpers]
  (->array (map (fn [p] (path/normalize (path/absolute p))) (sys/args))))

(defn case-of [stx c m]
  "The node STX, an assert of C with the message M, as a form that prints the
   case's line and raises nothing."
  (def ok (gensym))
  (def v (gensym))
  (syntax/rebuild stx
                  ['let [[ok v] (list 'protect c)]
                   (list 'println (list 'if (list 'and ok v) "PASS " "FAIL ") m)]))

(defn walk [stx]
  "STX with each assert in it as a case, and each quoted form as it stands."
  (def kind (syntax/kind stx))
  (def kids (syntax/children stx))
  (cond
    (has? |:quote :quasiquote| kind) stx
    (empty? kids) stx
    (and (= kind :list) (= 'assert (syntax/e (get kids 0))))
      (case-of stx (walk (get kids 1))
               (if (> (length kids) 2) (get kids 2) "assertion failed"))
    true (syntax/rebuild stx (map walk kids))))

(defn under [p]
  "The directory that holds the file P, as a prefix of each path inside it."
  (string (path/parent p) "/"))

(def roots [(under file) (under helpers)])

(defn walked? [p]
  "Whether the module at P loads from its syntax, with its assertions as cases."
  (any? (fn [root] (string/starts-with? p root)) roots))

(defn stand-ins [f]
  "F, the function of leek's helpers module, with each call of it answering
   the stand-ins of leek and refusal-of."
  (fn [& args]
    (def m (f ...args))
    (def inner (get m :leek))
    (put (put m
              :leek (fn [& xs]
                      (def [ok? r] (protect (inner ...xs)))
                      (if ok? r {:result [:raised r] :verdicts [] :err r})))
         :refusal-of (fn [thunk] (or (get (thunk) :err) {:error :none})))))

(def loaded @{})

(defn load-walked [p]
  "The value of the module at P, read under its own epoch, with each assertion
   as a case."
  (def forms (compile/read-forms (file/read p) p :module))
  (def value (import/load-syntax (walk (first forms))))
  (def kept (if (= p helpers) (stand-ins value) value))
  (put loaded p kept)
  kept)

(defn case-loader [request]
  "Answer the import REQUEST: a walked module from its syntax, once per path,
   and any other as import/load answers it."
  (def p (import/resolve (get request :spec) (get request :dir)))
  (cond
    (not (walked? p)) (import/load request)
    (has? loaded p) (get loaded p)
    true (load-walked p)))

(def forms (map walk (compile/read-forms (file/read file) file)))
(def thunk (get (get (compile/whole-module-syntax forms file) 0) 1))
(parameterize ((*loader* case-loader))
  (thunk))
