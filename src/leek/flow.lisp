(elle/epoch 20)
# audited: 2026-11-30
# Leek's rule of each terminator: a Jump and a Branch hand arguments to a block, a Return answers an effect, and an Unreachable stops.
# src/leek/rules.md

(fn []
  (def {:hand hand} ((import "./frames")))

  (defn jump [s]
    "Hand the step S's :args to its :target."
    (hand s:frame (get s:node :target) (get s:node :args [])))

  (defn branch [s]
    "Hand the arguments of the arm the step S's :cond chooses to that arm's block."
    (if (s:use :cond)
      (hand s:frame (get s:node :then-label) (get s:node :then-args []))
      (hand s:frame (get s:node :else-label) (get s:node :else-args []))))

  {:jump jump
   :branch branch
   :return (fn [s] {:effect :return :value (s:use :value)})
   :unreachable (fn [s] (s:stop :bad-operand))})
