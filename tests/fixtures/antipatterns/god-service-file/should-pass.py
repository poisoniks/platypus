from dataclasses import dataclass


@dataclass(frozen=True)
class OrderTotal:
    subtotal_cents: int
    tax_cents: int

    @property
    def total_cents(self) -> int:
        return self.subtotal_cents + self.tax_cents
