(elle/epoch 19)
# audited: 2026-11-28
# A macro's & parameter collects the arguments past its fixed and &opt ones, and a call short of the fixed ones fails to expand.
# docs/macros.md

(defmacro my-list (& items)
  `(list ,;items))

(defmacro my-add (first & rest)
  `(+ ,first ,;rest))

(defmacro my-when (test & body)
  `(if ,test
     (begin
       ,;body)
     nil))

(assert (= (my-list 1 2 3) (list 1 2 3))
        "a rest parameter alone collects every argument")
(assert (= (my-list) (list))
        "a rest parameter collects nothing from no arguments")
(assert (= (my-add 1 2 3) 6)
        "a fixed parameter takes its argument before the rest parameter")
(assert (= (my-when true 1 2 3) 3)
        "a rest parameter spliced into a body runs every form")

# The counter-factual: the rest began past every &opt name, not past the
# arguments the call gave, so a call that left out an &opt stopped the compile.
(defmacro opt-rest (a &opt b c & more)
  (list 'quote [a b c more]))
(assert (= (opt-rest 1) [1 nil nil ()])
        "a call may leave out every &opt before the rest")
(assert (= (opt-rest 1 2) [1 2 nil ()]) "a call may leave out one &opt")
(assert (= (opt-rest 1 2 3 4 5) [1 2 3 '(4 5)])
        "the rest collects the arguments past the &opt ones")

(let [[ok? _] (protect ((fn ()
                          (eval '(begin
                                   (defmacro at-least-two (a b & rest)
                                     `(list ,a ,b ,;rest))
                                   (at-least-two 1))))))]
  (assert (not ok?) "a call short of the fixed parameters fails to expand"))
