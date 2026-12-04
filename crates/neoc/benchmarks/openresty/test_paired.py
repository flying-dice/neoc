import copy
import unittest

from paired import grade


def evidence(neoc=100, resty=80):
    return {
        'schema': 1, 'runner': {'profile': 'test', 'arch': 'x86_64'},
        'control': {'runtime': 'fixture'},
        'rounds': 7, 'errors': {},
        'cases': {'json/read': {'fixture': 'abc', 'pairs': [
            {'iterations': 10, 'neoc_ns': neoc, 'openresty_ns': resty,
             'first': 'neoc' if n % 2 == 0 else 'openresty'} for n in range(7)]}}
    }


class PairedRegressionTests(unittest.TestCase):
    def test_same_and_improved(self):
        self.assertEqual(grade(evidence(), evidence()), [])
        self.assertEqual(grade(evidence(85), evidence()), [])

    def test_absolute_and_relative_cost(self):
        self.assertTrue(grade(evidence(140, 112), evidence()))
        self.assertTrue(grade(evidence(111, 72), evidence()))

    def test_incompatible_or_missing(self):
        for field in ('cases', 'runner', 'control'):
            other = copy.deepcopy(evidence())
            other[field] = {}
            self.assertTrue(grade(other, evidence()), field)
        other = evidence()
        other['cases']['json/read']['fixture'] = 'different'
        self.assertTrue(grade(other, evidence()))

    def test_neither_incomplete_nor_invalid_trials_can_be_promoted(self):
        for change in ('missing', 'zero', 'errors', 'rounds'):
            other = evidence()
            pairs = other['cases']['json/read']['pairs']
            if change == 'missing':
                pairs.pop()
            elif change == 'zero':
                pairs[0]['openresty_ns'] = 0
            elif change == 'errors':
                other['errors']['json/read'] = 'invalid result'
            else:
                other['rounds'] = 1
            self.assertTrue(grade(evidence(), other), change)
