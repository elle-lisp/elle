(elle/epoch 20)
# audited: 2026-12-01
# A break out of a tail block releases the parameters the block's fall-through tail call would have moved.
# docs/impl/region/anchors.md
#
# The block is the function's tail, and its fall-through tail-calls a closure
# with the function's heap parameters. That call moves each parameter into the
# callee, so the parameters have no release of their own on that path. The
# break leaves by the other path, and there each parameter is the function's
# to release. Counter-factual: the break path released nothing the tail call
# moves, so each call that broke left one region per heap parameter.
#
# This file is the LEAK gauge: an `arena/region-count` delta over a fixed
# window. The controls take the fall-through, and write the same two paths as
# an `if`.

(def window 300)

(include-file "gauge/window.lisp")

# The unused &opt keeps each call of callee a tail call: the graft refuses a
# callee with one, and a grafted callee leaves nothing to move a parameter into.
(defn callee [a b c &opt _]
  0)

(defn mk []
  (concat "ab" "cd"))

(defn broken [a b c n]
  (block (when (> n 0) (break 1))
    (callee a b c)))

(defn as-if [a b c n]
  (if (> n 0) 1 (callee a b c)))

(assert (= 1 (broken (mk) (mk) (mk) 1)) "the break answers the block")
(assert (= 0 (broken (mk) (mk) (mk) 0)) "the fall-through answers the call")

(def slack 50)

(each face [["a break out of the tail block" (fn [] (broken (mk) (mk) (mk) 1))]
            ["the fall-through tail call" (fn [] (broken (mk) (mk) (mk) 0))]
            ["the same paths as an if" (fn [] (as-if (mk) (mk) (mk) 1))]]
  (let [[label thunk] face
        regions (measure-regions thunk 20 window)]
    (println "  " label " " regions)
    (assert (< regions slack)
            (concat label ": regions grew by " (number->string regions)))))

(println "region-break-tail-moved: ok")
