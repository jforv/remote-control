import { describe, expect, it } from "vitest";
import { classifyRadialSector, snapFabToEdge } from "../utils/radialGeometry.js";

describe("radialGeometry", () => {
  it("respects inner dead-zone and classifies sectors", () => {
    expect(classifyRadialSector(4, 5, 24)).toBeNull();
    expect(classifyRadialSector(60, 10, 24)).toBe("Laser");
    expect(classifyRadialSector(0, 80, 24)).toBe("Spotlight");
  });

  it("snaps FAB to nearest horizontal edge", () => {
    expect(snapFabToEdge(60, 400, 20, 56)).toBe(20);
    expect(snapFabToEdge(300, 400, 20, 56)).toBe(324);
  });
});
