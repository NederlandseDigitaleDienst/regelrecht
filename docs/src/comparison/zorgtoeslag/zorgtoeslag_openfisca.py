"""Wet op de zorgtoeslag, article 2, for a single person, in OpenFisca.

Article 2(1): an insured person whose normpremie is lower than the
standaardpremie is entitled to the difference. Article 2(2) and (3): the
normpremie is 1.896% of the drempelinkomen, plus 13.7% of the income above it.
"""

from openfisca_core.entities import build_entity
from openfisca_core.parameters import ParameterNode
from openfisca_core.periods import DateUnit
from openfisca_core.simulations import SimulationBuilder
from openfisca_core.taxbenefitsystems import TaxBenefitSystem
from openfisca_core.variables import Variable

Persoon = build_entity(key="persoon", plural="personen", label="Persoon", is_person=True)

PARAMETERS = {
    "zorgtoeslag": {
        "drempelinkomen": {
            # Article 1(f). The value the practice reproduces, 205 euro below
            # what the letter gives (regelrecht issue #1429).
            "values": {"2025-01-01": 28200.96},
        },
        "percentage_drempelinkomen_alleenstaande": {
            "values": {"2025-01-01": 0.01896},  # Article 2(3)
        },
        "percentage_toetsingsinkomen": {
            "values": {"2025-01-01": 0.137},  # Article 2(3)
        },
        "standaardpremie": {
            # Article 4: set each year by ministerial regulation.
            "values": {"2025-01-01": 2112.00},
        },
    }
}


class toetsingsinkomen(Variable):
    value_type = float
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Toetsingsinkomen"


class normpremie(Variable):
    value_type = float
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Normpremie, article 2(2) and (3)"

    def formula(persoon, period, parameters):
        p = parameters(period).zorgtoeslag
        inkomen = persoon("toetsingsinkomen", period)
        boven_drempel = (inkomen - p.drempelinkomen).clip(min=0)
        return (
            p.percentage_drempelinkomen_alleenstaande * p.drempelinkomen
            + p.percentage_toetsingsinkomen * boven_drempel
        )


class hoogte_zorgtoeslag(Variable):
    value_type = float
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Zorgtoeslag, article 2(1)"

    def formula(persoon, period, parameters):
        standaardpremie = parameters(period).zorgtoeslag.standaardpremie
        return (standaardpremie - persoon("normpremie", period)).clip(min=0)


def build_system() -> TaxBenefitSystem:
    system = TaxBenefitSystem([Persoon])
    system.parameters = ParameterNode("", data=PARAMETERS)
    for variable in (toetsingsinkomen, normpremie, hoogte_zorgtoeslag):
        system.add_variable(variable)
    return system


def run(inkomen: float, year: str = "2025") -> float:
    """One case: the allowance for a single person with this income."""
    situation = {"personen": {"p": {"toetsingsinkomen": {year: inkomen}}}}
    simulation = SimulationBuilder().build_from_entities(build_system(), situation)
    return round(float(simulation.calculate("hoogte_zorgtoeslag", year)[0]), 2)


def curve(inkomens: list[float], year: str = "2025") -> dict[str, list[float]]:
    """Many cases in one simulation: OpenFisca computes every variable as a
    vector over all persons at once."""
    simulation = SimulationBuilder().build_default_simulation(build_system(), count=len(inkomens))
    simulation.set_input("toetsingsinkomen", year, inkomens)
    return {
        "normpremie": [round(float(v), 2) for v in simulation.calculate("normpremie", year)],
        "hoogte_zorgtoeslag": [round(float(v), 2) for v in simulation.calculate("hoogte_zorgtoeslag", year)],
    }
