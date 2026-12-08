"""Wet op de zorgtoeslag, articles 2 and 4, for a single person.

Article 2: an insured person whose normpremie is lower than the
standaardpremie is entitled to the difference. Article 4 leaves the
standaardpremie to the minister, so this module reads that parameter and
does not hold it.
"""

from openfisca_core.periods import DateUnit
from openfisca_core.variables import Variable

from stelsel import Person

PARAMETERS = {
    "healthcare_allowance": {
        "threshold_income": {"values": {"2025-01-01": 28200.96}},
        "threshold_income_rate_single": {"values": {"2025-01-01": 0.01896}},
        "assessed_income_rate": {"values": {"2025-01-01": 0.137}},
    }
}


class assessed_income(Variable):
    value_type = float
    entity = Person
    definition_period = DateUnit.YEAR
    label = "Assessed income"


class allowance_amount(Variable):
    value_type = float
    entity = Person
    definition_period = DateUnit.YEAR
    label = "Healthcare allowance, article 2"

    def formula(person, period, parameters):
        p = parameters(period).healthcare_allowance
        income = person("assessed_income", period)
        above_threshold = (income - p.threshold_income).clip(min=0)
        norm_premium = (
            p.threshold_income_rate_single * p.threshold_income
            + p.assessed_income_rate * above_threshold
        )
        return (p.standard_premium - norm_premium).clip(min=0)


VARIABLES = [assessed_income, allowance_amount]
