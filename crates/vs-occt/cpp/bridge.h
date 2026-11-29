// Thin C++ layer over OpenCascade for vs-occt. Every entry point catches
// OCCT's Standard_Failure (which is not a std::exception) and rethrows it as
// std::runtime_error, so cxx turns it into a Rust Result instead of aborting.
#pragma once
#include <memory>
#include <TopoDS_Shape.hxx>
#include "rust/cxx.h"

namespace vs_occt {

struct MeshOut;
struct EdgeInfo;
struct MeasureOut;

class Shape {
public:
  explicit Shape(TopoDS_Shape s) : shape(std::move(s)) {}
  TopoDS_Shape shape;
};

rust::String occt_version();

std::unique_ptr<Shape> make_box(double dx, double dy, double dz);
std::unique_ptr<Shape> make_cylinder(double radius, double height);
std::unique_ptr<Shape> make_sphere(double radius);
// Closed polygon in the XY plane (x0, y0, x1, y1, ...) extruded along +Z.
std::unique_ptr<Shape> extrude_polygon(rust::Slice<const double> xy, double height);
// Rotation quaternion (x, y, z, w) then translation (tx, ty, tz).
std::unique_ptr<Shape> transformed(const Shape &s, rust::Slice<const double> qt);
// op: 0 union, 1 cut (a - b), 2 intersect.
std::unique_ptr<Shape> boolean_op(const Shape &a, const Shape &b, uint8_t op);
// Edge indices are 1-based, from edges(); an empty list means every edge.
std::unique_ptr<Shape> fillet_edges(const Shape &s, rust::Slice<const uint32_t> edges, double radius);
std::unique_ptr<Shape> chamfer_edges(const Shape &s, rust::Slice<const uint32_t> edges, double distance);

rust::Vec<EdgeInfo> edges(const Shape &s);
MeshOut tessellate(const Shape &s, double linear, double angular);
MeasureOut measure(const Shape &s);

// Serialize to/from OCCT's binary B-rep format (for the worker cache).
rust::Vec<uint8_t> to_brep(const Shape &s);
std::unique_ptr<Shape> from_brep(rust::Slice<const uint8_t> data);

} // namespace vs_occt
