/**
 * Miles or kilometres, remembered on this device until there is a settings
 * screen. Miles by default, like the domain (product D10).
 */
import { useState } from "react";

import type { DistanceUnitDto } from "../bindings";

const KEY = "gymos.distanceUnit";

export function useDistanceUnit(): [DistanceUnitDto, (unit: DistanceUnitDto) => void] {
  const [unit, setUnit] = useState<DistanceUnitDto>(() => (localStorage.getItem(KEY) === "km" ? "km" : "mi"));
  return [
    unit,
    (chosen) => {
      localStorage.setItem(KEY, chosen);
      setUnit(chosen);
    },
  ];
}
