#include "vs-occt/cpp/bridge.h"
#include "vs-occt/src/lib.rs.h"

#include <sstream>
#include <stdexcept>
#include <string>

#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepGProp.hxx>
#include <BRepGProp_Face.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRep_Tool.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BinTools.hxx>
#include <Bnd_Box.hxx>
#include <GProp_GProps.hxx>
#include <Poly_Triangulation.hxx>
#include <Standard_Failure.hxx>
#include <Standard_Version.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <gp_Quaternion.hxx>
#include <gp_Trsf.hxx>

namespace vs_occt {

namespace {

template <typename F> auto guarded(const char *what, F &&f) -> decltype(f()) {
  try {
    return f();
  } catch (const Standard_Failure &e) {
    std::string msg = std::string(what) + ": " + e.GetMessageString();
    throw std::runtime_error(msg);
  }
}

std::unique_ptr<Shape> wrap(const TopoDS_Shape &s, const char *what) {
  if (s.IsNull()) {
    throw std::runtime_error(std::string(what) + ": produced an empty shape");
  }
  return std::make_unique<Shape>(s);
}

// For operations that can "succeed" with a broken result (fillets that eat
// whole faces, booleans on touching shapes): reject invalid solids.
std::unique_ptr<Shape> wrap_checked(const TopoDS_Shape &s, const char *what) {
  auto out = wrap(s, what);
  if (!BRepCheck_Analyzer(out->shape).IsValid()) {
    throw std::runtime_error(std::string(what) + ": result is not a valid solid");
  }
  return out;
}

} // namespace

rust::String occt_version() { return rust::String(OCC_VERSION_COMPLETE); }

std::unique_ptr<Shape> make_box(double dx, double dy, double dz) {
  return guarded("box", [&] { return wrap(BRepPrimAPI_MakeBox(dx, dy, dz).Shape(), "box"); });
}

std::unique_ptr<Shape> make_cylinder(double radius, double height) {
  return guarded("cylinder",
                 [&] { return wrap(BRepPrimAPI_MakeCylinder(radius, height).Shape(), "cylinder"); });
}

std::unique_ptr<Shape> make_sphere(double radius) {
  return guarded("sphere", [&] { return wrap(BRepPrimAPI_MakeSphere(radius).Shape(), "sphere"); });
}

std::unique_ptr<Shape> extrude_polygon(rust::Slice<const double> xy, double height) {
  return guarded("extrude", [&] {
    if (xy.size() < 6 || xy.size() % 2 != 0) {
      throw std::runtime_error("extrude: need at least 3 points");
    }
    BRepBuilderAPI_MakePolygon poly;
    for (size_t i = 0; i < xy.size(); i += 2) {
      poly.Add(gp_Pnt(xy[i], xy[i + 1], 0.0));
    }
    poly.Close();
    if (!poly.IsDone()) {
      throw std::runtime_error("extrude: invalid polygon");
    }
    BRepBuilderAPI_MakeFace face(poly.Wire(), Standard_True);
    if (!face.IsDone()) {
      throw std::runtime_error("extrude: polygon is not planar or self-intersects");
    }
    BRepPrimAPI_MakePrism prism(face.Face(), gp_Vec(0, 0, height));
    return wrap(prism.Shape(), "extrude");
  });
}

std::unique_ptr<Shape> transformed(const Shape &s, rust::Slice<const double> qt) {
  return guarded("transform", [&] {
    if (qt.size() != 7) {
      throw std::runtime_error("transform: expected 7 values");
    }
    gp_Trsf t;
    t.SetTransformation(gp_Quaternion(qt[0], qt[1], qt[2], qt[3]), gp_Vec(qt[4], qt[5], qt[6]));
    return wrap(BRepBuilderAPI_Transform(s.shape, t, Standard_True).Shape(), "transform");
  });
}

std::unique_ptr<Shape> boolean_op(const Shape &a, const Shape &b, uint8_t op) {
  return guarded("boolean", [&] {
    TopoDS_Shape r;
    switch (op) {
    case 0: r = BRepAlgoAPI_Fuse(a.shape, b.shape).Shape(); break;
    case 1: r = BRepAlgoAPI_Cut(a.shape, b.shape).Shape(); break;
    case 2: r = BRepAlgoAPI_Common(a.shape, b.shape).Shape(); break;
    default: throw std::runtime_error("boolean: unknown op");
    }
    return wrap_checked(r, "boolean");
  });
}

namespace {
template <typename Maker, typename Add>
std::unique_ptr<Shape> edge_op(const Shape &s, rust::Slice<const uint32_t> ids, const char *what, Add add) {
  return guarded(what, [&] {
    TopTools_IndexedMapOfShape map;
    TopExp::MapShapes(s.shape, TopAbs_EDGE, map);
    Maker maker(s.shape);
    if (ids.empty()) {
      for (int i = 1; i <= map.Extent(); ++i) add(maker, TopoDS::Edge(map(i)));
    } else {
      for (uint32_t id : ids) {
        if (id < 1 || static_cast<int>(id) > map.Extent()) {
          throw std::runtime_error(std::string(what) + ": edge index out of range");
        }
        add(maker, TopoDS::Edge(map(static_cast<int>(id))));
      }
    }
    maker.Build();
    if (!maker.IsDone()) {
      throw std::runtime_error(std::string(what) + ": failed (radius too large for the geometry?)");
    }
    return wrap_checked(maker.Shape(), what);
  });
}
} // namespace

std::unique_ptr<Shape> fillet_edges(const Shape &s, rust::Slice<const uint32_t> edges, double radius) {
  return edge_op<BRepFilletAPI_MakeFillet>(
      s, edges, "fillet", [&](BRepFilletAPI_MakeFillet &m, const TopoDS_Edge &e) { m.Add(radius, e); });
}

std::unique_ptr<Shape> chamfer_edges(const Shape &s, rust::Slice<const uint32_t> edges, double distance) {
  return edge_op<BRepFilletAPI_MakeChamfer>(
      s, edges, "chamfer", [&](BRepFilletAPI_MakeChamfer &m, const TopoDS_Edge &e) { m.Add(distance, e); });
}

rust::Vec<EdgeInfo> edges(const Shape &s) {
  return guarded("edges", [&] {
    rust::Vec<EdgeInfo> out;
    TopTools_IndexedMapOfShape map;
    TopExp::MapShapes(s.shape, TopAbs_EDGE, map);
    for (int i = 1; i <= map.Extent(); ++i) {
      const TopoDS_Edge &e = TopoDS::Edge(map(i));
      EdgeInfo info{};
      info.index = static_cast<uint32_t>(i);
      if (BRep_Tool::Degenerated(e)) {
        info.degenerate = true;
        out.push_back(info);
        continue;
      }
      BRepAdaptor_Curve c(e);
      double u0 = c.FirstParameter(), u1 = c.LastParameter();
      gp_Pnt a = c.Value(u0), m = c.Value((u0 + u1) / 2), b = c.Value(u1);
      info.start = {a.X(), a.Y(), a.Z()};
      info.mid = {m.X(), m.Y(), m.Z()};
      info.end = {b.X(), b.Y(), b.Z()};
      info.straight = c.GetType() == GeomAbs_Line;
      out.push_back(info);
    }
    return out;
  });
}

MeshOut tessellate(const Shape &s, double linear, double angular) {
  return guarded("tessellate", [&] {
    BRepMesh_IncrementalMesh mesher(s.shape, linear, Standard_False, angular, Standard_True);
    MeshOut out;
    for (TopExp_Explorer ex(s.shape, TopAbs_FACE); ex.More(); ex.Next()) {
      const TopoDS_Face &face = TopoDS::Face(ex.Current());
      TopLoc_Location loc;
      Handle(Poly_Triangulation) tri = BRep_Tool::Triangulation(face, loc);
      if (tri.IsNull()) continue;
      const gp_Trsf trsf = loc.Transformation();
      const bool reversed = face.Orientation() == TopAbs_REVERSED;
      const uint32_t base = static_cast<uint32_t>(out.positions.size() / 3);
      BRepGProp_Face props(face);
      for (int i = 1; i <= tri->NbNodes(); ++i) {
        gp_Pnt p = tri->Node(i).Transformed(trsf);
        out.positions.push_back(static_cast<float>(p.X()));
        out.positions.push_back(static_cast<float>(p.Y()));
        out.positions.push_back(static_cast<float>(p.Z()));
        gp_Vec n(0, 0, 1);
        if (tri->HasUVNodes()) {
          gp_Pnt2d uv = tri->UVNode(i);
          gp_Pnt sp;
          props.Normal(uv.X(), uv.Y(), sp, n); // accounts for face orientation
          if (n.SquareMagnitude() > 1e-20) n.Normalize();
          n.Transform(trsf);
        }
        out.normals.push_back(static_cast<float>(n.X()));
        out.normals.push_back(static_cast<float>(n.Y()));
        out.normals.push_back(static_cast<float>(n.Z()));
      }
      for (int i = 1; i <= tri->NbTriangles(); ++i) {
        int a, b, c;
        tri->Triangle(i).Get(a, b, c);
        if (reversed) std::swap(b, c);
        out.indices.push_back(base + a - 1);
        out.indices.push_back(base + b - 1);
        out.indices.push_back(base + c - 1);
      }
    }
    return out;
  });
}

MeasureOut measure(const Shape &s) {
  return guarded("measure", [&] {
    GProp_GProps props;
    BRepGProp::VolumeProperties(s.shape, props);
    Bnd_Box box;
    BRepBndLib::AddOptimal(s.shape, box, Standard_False, Standard_False);
    MeasureOut out{};
    out.volume = props.Mass();
    if (!box.IsVoid()) {
      double x0, y0, z0, x1, y1, z1;
      box.Get(x0, y0, z0, x1, y1, z1);
      out.min = {x0, y0, z0};
      out.max = {x1, y1, z1};
    }
    return out;
  });
}

rust::Vec<uint8_t> to_brep(const Shape &s) {
  return guarded("to_brep", [&] {
    std::ostringstream os(std::ios::binary);
    BinTools::Write(s.shape, os);
    std::string bytes = os.str();
    rust::Vec<uint8_t> out;
    out.reserve(bytes.size());
    for (char c : bytes) out.push_back(static_cast<uint8_t>(c));
    return out;
  });
}

std::unique_ptr<Shape> from_brep(rust::Slice<const uint8_t> data) {
  return guarded("from_brep", [&] {
    std::istringstream is(std::string(reinterpret_cast<const char *>(data.data()), data.size()),
                          std::ios::binary);
    TopoDS_Shape s;
    BinTools::Read(s, is);
    return wrap(s, "from_brep");
  });
}

} // namespace vs_occt
