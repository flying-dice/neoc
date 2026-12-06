Feature: Encode a list of integers as JSON
  As a module developer trying the neoc module kit
  I want the smallest module it can spec, bench and cover
  So that I can see the whole pipeline work before I write my own

  Scenario: A list of integers becomes a JSON array
    When I call kit_example.encode_ints({ 1, 2, 3 })
    Then I get the value "[1,2,3]"

  Scenario: An empty list is an empty array
    When I call kit_example.encode_ints({})
    Then I get the value "[]"

  Scenario: A list holding something that is not an integer is refused
    When I call kit_example.encode_ints({ 1, "two" })
    Then the call raises "whole number"
