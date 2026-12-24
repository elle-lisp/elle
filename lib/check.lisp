(elle/epoch 22)
; audited: 2026-12-25
;; Property-based testing: generators, every small case up to a bound, random cases past it, and a shrunk counterexample.
;; docs/stdlib/check.md
;; docs/stdlib/check/data.md
;; docs/stdlib/check/overview.md
;;
;; Loaded via: (def check ((import "std/check")))

(fn []
  (def errors ((import "std/check/errors")))
  (def source ((import "std/check/source") :errors errors))
  (def form ((import "std/check/form") :source source))
  (def random ((import "std/check/random") :source source))
  (def walk ((import "std/check/walk") :form form))
  (def case ((import "std/check/case")))
  (def slots ((import "std/check/slots")))
  (def pairs
    ((import "std/check/pairs") :source source :random random :case case
                                :slots slots))
  (def reflect
    ((import "std/check/reflect") :errors errors :source source :case case))
  (def back ((import "std/check/back") :errors errors :reflect reflect))
  (def gen
    ((import "std/check/gen") :errors errors :source source :reflect reflect
                              :back back))
  (def data
    ((import "std/check/data") :errors errors :gen gen :reflect reflect
                               :back back))
  (def float
    ((import "std/check/float") :errors errors :gen gen :reflect reflect
                                :back back))
  (def cluster ((import "std/check/cluster")))
  (def text
    ((import "std/check/text") :errors errors :cluster cluster :reflect reflect))
  (def value
    ((import "std/check/value") :errors errors :gen gen :data data :float float
                                :text text))
  (def pace ((import "std/check/pace")))
  (def edits ((import "std/check/edits") :form form :source source))
  (def shrink
    ((import "std/check/shrink") :form form :source source :case case
                                 :edits edits :pace pace))
  (def explain
    ((import "std/check/explain") :source source :random random :case case
                                  :pace pace))
  (def settings ((import "std/check/settings")))
  (def options
    ((import "std/check/options") :errors errors :reflect reflect
                                  :settings settings))
  (def store ((import "std/check/store") :settings settings))
  (def classes ((import "std/check/classes") :errors errors))
  (def search
    ((import "std/check/search") :source source :case case :classes classes
                                 :pace pace))
  (def runner
    ((import "std/check/run") :errors errors :settings settings :options options
                              :store store :source source :random random
                              :walk walk :pairs pairs :case case :search search
                              :shrink shrink :explain explain :pace pace))

  {:constant gen:constant
   :bool gen:bool
   :int gen:int
   :element gen:element
   :one-of gen:one-of
   :array-of gen:array-of
   :tuple gen:tuple
   :map gen:map
   :bind gen:bind
   :filter gen:filter
   :function gen:function
   :assume gen:assume
   :reflect reflect:reflect
   :reflective reflect:reflective
   :classify classes:classify
   :cover classes:cover
   :float float:float
   :string text:string
   :unicode text:unicode
   :grapheme text:grapheme
   :codepoint text:codepoint
   :keyword text:keyword
   :bytes data:bytes
   :struct data:struct
   :unique data:unique
   :set-of data:set-of
   :recursive data:recursive
   :value value:value
   :run runner:run
   :assert runner:assert
   :enumerate runner:enumerate
   :sample runner:sample})
