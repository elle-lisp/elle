(elle/epoch 20)
# audited: 2026-12-01
# A top-level var a top-level loop assigns, and a later defn reads, keeps the top-level frame whole.
# docs/bindings.md
#
# The defn captures the var, so the var lives in a cell, and the loop assigns
# it through the cell. The counter-factual corrupted the top-level frame: on a
# loop of two passes or more, the print after the defn found nil where its
# port stood, and a larger program panicked on a local index past the stack.

(var flag false)
(def items ["a" "--x" "c"])
(var i 0)
(while (< i (length items))
  (let [a (get items i)]
    (when (= a "--x") (assign flag true))
    (assign i (+ i 1))))

(assert (= i 3) "the loop ran every pass")
(println "loop done " i)

(defn main []
  (when flag :seen))

(assert (= (main) :seen) "the defn reads what the loop assigned")

# The trap: the corruption moved with the count of forms after the loop, and
# one more form after this print hid it. So the print that read the corrupted
# frame stays the last form.
(println "main answers " (main))
