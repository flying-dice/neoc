import copy
import unittest

from paired import assess, grade, ratio_check, validate_comparator


def evidence(neoc=100, resty=80):
    return {
        'schema': 1, 'runner': {'profile': 'test', 'arch': 'x86_64'},
        'control': {'runtime': 'fixture'},
        'rounds': 7, 'errors': {},
        'cases': {'json/read': {'fixture': 'abc', 'pairs': [
            {'iterations': 10, 'neoc_ns': neoc, 'openresty_ns': resty,
             'first': 'neoc' if n % 2 == 0 else 'openresty'} for n in range(7)]}}
    }


class PairedRatioTests(unittest.TestCase):
    def test_each_workload_is_labelled_by_its_own_paired_ratio_and_none_fails_the_lane(self):
        for neoc, resty, bucket in ((100, 100, 'passed'), (125, 100, 'warnings'), (160, 100, 'over_limit')):
            self.assertEqual(len(ratio_check(evidence(neoc, resty))[bucket]), 1, (neoc, resty))

    def test_the_self_baseline_comparison_stays_report_only_for_the_ratio(self):
        self.assertEqual(grade(evidence(160, 100), evidence(160, 100)), [])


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

    def test_standalone_samples_are_checked_without_a_paired_row(self):
        report = evidence()
        report['cases'] = {}
        report['neoc_only'] = {'worker': {'fixture': 'xyz', 'samples': [
            {'iterations': 2, 'neoc_ns': 12} for _ in range(report['rounds'])]}}
        self.assertEqual(grade(report, report), [])
        slower = copy.deepcopy(report)
        for sample in slower['neoc_only']['worker']['samples']:
            sample['neoc_ns'] *= 2
        self.assertTrue(grade(slower, report))
        slower['neoc_only']['worker']['samples'].pop()
        self.assertTrue(grade(slower, slower))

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


class ParityTests(unittest.TestCase):
    def setUp(self):
        self.meta = dict(kind='native', provider='OpenResty', api='ngx.example',
                         source='https://example.org/api', parity='matched', limits='One warm call.', timed=True)
        self.measurement = evidence()['cases']['json/read']

    def test_missing_or_substitute_comparator_cannot_certify_a_time(self):
        with self.assertRaises(ValueError):
            validate_comparator('example', {**self.meta, 'kind': 'unmatched'})

    def test_changed_workload_or_control_never_inherits_an_old_time(self):
        for fixture, control in [('different', True), ('abc', False)]:
            status, values = assess(self.meta, self.measurement, fixture, control)
            self.assertEqual((status, values), ('pending calibration', {}))

    def test_partial_feature_can_time_the_same_user_operation(self):
        status, values = assess({**self.meta, 'parity': 'partial'}, self.measurement, 'abc', True)
        self.assertEqual(status, 'neoc slower')
        self.assertEqual(values['paired_cost_ratio'], 1.25)

    def test_unqualified_fixture_has_no_public_ratio(self):
        self.assertEqual(assess({**self.meta, 'timed': False}, self.measurement, 'abc', True),
                         ('no comparable timing', {}))
