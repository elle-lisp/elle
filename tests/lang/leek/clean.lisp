(elle/epoch 20)
# audited: 2026-11-30
# Each clean unit of leek's tests by name, with its arguments: the units the law of planting reads.
# src/leek/plant.md
# tests/lang/overview.md
#
# A test that adds a clean unit defines it in one of the files below, and
# names it here. A unit that draws a verdict stays in its own test file.

(include-file "units.lisp")
(include-file "calls.lisp")
(include-file "cells.lisp")
(include-file "plain.lisp")
(include-file "consts.lisp")
(include-file "reads.lisp")
(include-file "ascall.lisp")
(include-file "outside.lisp")
(include-file "deep.lisp")
(include-file "declared.lisp")
(include-file "fibers.lisp")
(include-file "structs.lisp")
(include-file "entries.lisp")
(include-file "shapes.lisp")

(def clean-units
  [["pair-reader :first" [(pair-reader :first)] []]
   ["pair-reader :rest" [(pair-reader :rest)] []] ["chooses 7" [chooses] [7]]
   ["chooses false" [chooses] [false]] ["frees-nothing" [frees-nothing] []]
   ["owner-twin" [owner-twin] []] ["popped" [popped] []]
   ["immediates" [immediates] []] ["stored-twin" [stored-twin] []]
   ["frozen-twin" [frozen-twin] []] ["itself" [itself] []]
   ["equals" [equals] []] ["inserted" [inserted] []] ["grown" [grown] []]
   ["self" [self] []] ["owned-twin" [owned-twin] []]
   ["through-twin" [through-twin] []] ["dropped-twin" [dropped-twin] []]
   ["returned" [returned] []] ["again-twin" [again-twin] []]
   ["picks" [picks] [7 8]] ["three-steps" [three-steps] []]
   ["caller :first" [(caller :first) pairs-up] []]
   ["caller :rest" [(caller :rest) pairs-up] []]
   ["borrows" [borrows measures] []] ["moved-in" [moved-in measures] []]
   ["frees-self-twin" [runs-k frees-self-twin] []]
   ["drops-twin" [holds drops-twin] []] ["tails" [tails ends] []]
   ["native-tail" [native-tail] []] ["walks" [walks heads] []]
   ["loads" [loads] []] ["stores" [stores] []]
   ["cell-borrows" [cell-borrows] []] ["cell-owns-twin" [cell-owns-twin] []]
   ["swapped" [swapped] []] ["shares" [shares sets] []]
   ["src-reader :array-mut-len" [(src-reader :array-mut-len)] []]
   ["src-reader :type-of" [(src-reader :type-of)] []]
   ["src-reader :is-array-mut" [(src-reader :is-array-mut)] []]
   ["same" [same] []] ["twins" [twins] []] ["bounded" [bounded] []]
   ["template-reader string" [(template-reader "abc" (kind-of :type-of 1 0))] []]
   ["template-reader pair" [(template-reader (quote (1)) (part-of :first 1 0))]
    []] ["template-reader array" [(template-reader [1 2] (length-of 1 0))] []]
   ["leaf-equals" [leaf-equals] []] ["leaf-paired" [leaf-paired] []]
   ["first-or-nil" [(template-reader (pair 1 2) (kind-of :first-or-nil 1 0))] []]
   ["rest-or-nil" [(template-reader (pair 1 2) (kind-of :rest-or-nil 1 0))] []]
   ["first-destructure"
    [(template-reader (pair 1 2) (kind-of :first-destructure 1 0))] []]
   ["rest-destructure"
    [(template-reader (pair 1 2) (kind-of :rest-destructure 1 0))] []]
   ["array-mut-ref-or-nil"
    [(template-reader [1 2] (ref-of :array-mut-ref-or-nil 1 0 1))] []]
   ["array-mut-ref-destructure"
    [(template-reader [1 2] (ref-of :array-mut-ref-destructure 1 0 1))] []]
   ["text-holds b" [(text-holds "b")] []] ["or-nil-twin" [or-nil-twin] []]
   ["freeze-twin" [freeze-twin] []] ["pushes" [pushes] []]
   ["suspends" [suspends gives] []] ["suspends-native" [suspends-native] []]
   ["sliced" [sliced] []] ["slice-twin" [slice-twin] []]
   ["constant-reader string" [(constant-reader text (kind-of :type-of 1 0))] []]
   ["constant-pair one" [(constant-pair text text)] []]
   ["constant-pair two" [(constant-pair text twin)] []]
   ["calls-constant" [calls-constant loads-text] []]
   ["borrows-constant" [borrows-constant] []] ["cyclic" [cyclic] []]
   ["two-paths" [two-paths] []]
   ["text-compare :eq" [(text-compare :eq "abc")] []]
   ["text-compare :lt" [(text-compare :lt "abd")] []]
   ["equal-inside" [equal-inside] []] ["paired" [paired] []]
   ["head-twin" [head-twin] []] ["appended" [appended] []]
   ["listed" [listed] []] ["staged 1" (staged 1 nil) []]
   ["staged 2" (staged 2 nil) []] ["staged value" (staged 1 "fiber/value") []]
   ["first-param" first-param []] ["handed" handed []] ["tidy" tidy []]
   ["abandoned-twin" abandoned-twin []] ["parked" parked []] ["taken" taken []]
   ["released-inside" released-inside []] ["typed" (typed :type-of) []]
   ["recovers" recovers []] ["keyed :k" [(keyed :k)] []]
   ["keyed :j" [(keyed :j)] []] ["boxed" [boxed] []]
   ["gets or-nil :k" [(gets :struct-get-or-nil :k)] []]
   ["gets or-nil :j" [(gets :struct-get-or-nil :j)] []]
   ["gets destructure :k" [(gets :struct-get-destructure :k)] []]
   ["by-key" [by-key] []] ["rests" [rests] []]
   ["rest-holds :k" [(rest-holds :k)] []] ["rest-holds :j" [(rest-holds :j)] []]
   ["rests-nothing" [rests-nothing] []]
   ["on-array or-nil"
    [(on-array [(key-of :struct-get-or-nil 1 0 :k) (kind-of :is-nil 2 1)] 2)] []]
   ["on-array has-key" [(on-array [(key-of :struct-has-key 1 0 :k)] 1)] []]
   ["on-seven or-nil"
    (on-seven [(key-of :struct-get-or-nil 1 0 :k) (kind-of :is-nil 2 1)] 2) []]
   ["on-seven has-key" (on-seven [(key-of :struct-has-key 1 0 :k)] 1) []]
   ["error-key :kind" (error-key :struct-get-or-nil :kind) []]
   ["error-key :error" (error-key :struct-has-key :error) []]
   ["error-key host" (error-key :struct-get-or-nil :error :over pushes-frozen)
    []]
   ["error-key :message"
    (error-key :struct-has-key :message :over pushes-frozen) []]
   ["error-rest :kind" (error-rest [:error] :kind) []]
   ["error-rest host" (error-rest [:message] :error :over pushes-frozen) []]
   ["keyed :k @struct" [(keyed :k "@struct")] []]
   ["keyed :j @struct" [(keyed :j "@struct")] []]
   ["read-by or-nil" [(read-by :struct-get-or-nil)] []]
   ["read-by destructure" [(read-by :struct-get-destructure)] []]
   ["read-by has-key" [(read-by :struct-has-key)] []]
   ["rested :j" [(rested (fn [r] (key-of :struct-get-or-nil 7 r :j)))] []]
   ["rested type" [(rested (fn [r] (kind-of :type-of 7 r)))] []]
   ["set-made" [(set-made :type-of)] []] ["set-holds" [set-holds] []]
   ["stringed" [stringed] []] ["string-borrows" [string-borrows] []]
   ["byted" [byted] []]])
