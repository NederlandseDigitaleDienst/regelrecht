"""What the page needs around the regulations to run them: the entity they
share, a system built from the modules that are switched on, and one decision.
None of this is counted as a regulation.
"""

import importlib

from openfisca_core.entities import build_entity
from openfisca_core.parameters import ParameterNode
from openfisca_core.simulations import SimulationBuilder
from openfisca_core.taxbenefitsystems import TaxBenefitSystem

Persoon = build_entity(key="persoon", plural="personen", label="Persoon", is_person=True)


def _merge(into: dict, other: dict) -> dict:
    for key, value in other.items():
        if isinstance(value, dict) and isinstance(into.get(key), dict):
            _merge(into[key], value)
        else:
            into[key] = value
    return into


def build_system(names: list[str]) -> TaxBenefitSystem:
    modules = [importlib.import_module(name) for name in names]
    system = TaxBenefitSystem([Persoon])
    parameters: dict = {}
    for module in modules:
        _merge(parameters, getattr(module, "PARAMETERS", {}))
        for variable in getattr(module, "VARIABLES", []):
            system.add_variable(variable)
    system.parameters = ParameterNode("", data=parameters)
    for module in modules:
        if hasattr(module, "REFORM"):
            system = module.REFORM(system)
    return system


def decide(names: list[str], ask: list[str], inputs: dict, year: str = "2025") -> dict:
    """One person, the given inputs, and the variables the caller asks for."""
    simulation = SimulationBuilder().build_default_simulation(build_system(names), count=1)
    for name, value in inputs.items():
        simulation.set_input(name, year, [value])
    return {name: simulation.calculate(name, year)[0].item() for name in ask}
