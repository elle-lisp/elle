(elle/epoch 22)
; audited: 2026-12-23
; The module the spec tests share: the documents each test file checks, and the check of a document's fences.
; docs/spec.md
; tests/lang/overview.md

(fn []
  (def root
    (path/join (path/parent (get (meta/location) :file)) "../../../docs/spec"))

  ; The file spec-NAME.lisp checks the group NAME, and spec.lisp checks every
  ; document that no group names.
  (def groups
    {:calls ["aliased.md" "borrows.md" "call.md" "crossing.md" "indirect.md"
             "itself.md" "linked.md" "owner.md" "owning.md" "payload.md"
             "place.md" "replace.md" "return.md" "sink.md" "states.md"
             "stored.md"]
     :faults ["faults.md" "refusals.md"]
     :recursion ["group.md" "mutual.md" "recursion.md" "steps.md"]
     :verified ["accepted.md" "taken.md"]})

  (defn documents []
    "The file name of every spec document, as a sorted array."
    (sort (filter (fn [file]
                    (and (= "md" (path/extension file)) (not= file "AGENTS.md")))
                  (->array (file/ls root)))))

  (defn ungrouped []
    "The documents that no group names."
    (let [named (set ...(mapcat (fn [name] (get groups name))
                                (->array (keys groups))))]
      (filter (fn [file] (not (has? named file))) (documents))))

  ; A document imports each document whose functions it calls, and the default
  ; loader runs a module again at every import, so the tree would build its
  ; documents thousands of times. This loader loads each path once, and its
  ; answer calls the module's function once. A call with arguments, as std/proof
  ; makes of its parts, is a parametric module's, and runs each time.
  (def loaded @{})

  (defn load-once [request]
    "The module REQUEST names, loaded once per path. A module that is a function
     answers as one that calls it the first time with no arguments and answers
     that value after, and calls it anew with arguments."
    (let [path (import/resolve (get request :spec) (get request :dir))]
      (unless (has? loaded path)
        (let [f (import/load request)
              @called false
              @value nil]
          (put loaded path
               (if (closure? f)
                 (fn [& args]
                   (cond
                     (nonempty? args) (f ...args)
                     called value
                     true
                       (begin
                         (assign value (f))
                         (assign called true)
                         value)))
                 f))))
      (get loaded path)))

  (defn once [thunk]
    "Run THUNK with each import it makes answered by load-once."
    (parameterize ((*loader* load-once))
      (thunk)))

  (defn document [file]
    "The struct the spec document FILE answers, or nil for one that holds no fence."
    (def [ok? m]
      (once (fn [] (protect (import (string "../../../docs/spec/" file))))))
    (cond
      ok? (once m)
      (string/contains? (get m :message) "holds 0 forms") nil
      (error m)))

  (defn check-fence [file fence]
    "Run the check of FENCE, of the document FILE, and compile its source."
    (fence:check)
    (when (string? fence:source)
      (let [where (string file ":" fence:name)
            unit (compile/lir fence:source where)]
        (assert (any? (fn [fun] (= (get fun :name) fence:name)) unit)
                (string where " defines a function of the fence's name")))))

  (defn check-documents [files]
    "Check every fence of the documents FILES. Answer how many fences there are."
    (def @checked 0)
    (each file in files
      (let [doc (document file)]
        (unless (nil? doc)
          (each fence in (get doc :fences)
            (check-fence file fence)
            (assign checked (+ checked 1))))))
    checked)

  (defn check-group [name]
    "Check every fence of the documents the group NAME holds, which hold some."
    (assert (< 0 (check-documents (get groups name)))
            (string "the group " name " holds a fence")))

  {:groups groups
   :documents documents
   :ungrouped ungrouped
   :check-documents check-documents
   :check-group check-group})
