//! JSON serialization and deserialization for scene graph entities using rustflow_stdx::json::JsonValue.

use crate::scene::*;
use rustflow_stdx::json::JsonValue;

impl ColorRgba {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("r", JsonValue::Number(self.r as f64));
        obj.insert("g", JsonValue::Number(self.g as f64));
        obj.insert("b", JsonValue::Number(self.b as f64));
        obj.insert("a", JsonValue::Number(self.a as f64));
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let r = v.get("r").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let g = v.get("g").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let b = v.get("b").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let a = v.get("a").and_then(|val| val.as_f32()).unwrap_or(1.0);
        Ok(Self { r, g, b, a })
    }
}

impl BorderStyle {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            BorderStyle::Solid => "Solid".to_string(),
            BorderStyle::Dashed => "Dashed".to_string(),
            BorderStyle::Dotted => "Dotted".to_string(),
            BorderStyle::DashDot => "DashDot".to_string(),
            BorderStyle::Double => "Double".to_string(),
            BorderStyle::None => "None".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("Solid") => Ok(BorderStyle::Solid),
            Some("Dashed") => Ok(BorderStyle::Dashed),
            Some("Dotted") => Ok(BorderStyle::Dotted),
            Some("DashDot") => Ok(BorderStyle::DashDot),
            Some("Double") => Ok(BorderStyle::Double),
            Some("None") => Ok(BorderStyle::None),
            _ => Ok(BorderStyle::Solid),
        }
    }
}

impl PortDensity {
    pub fn to_json(&self) -> JsonValue {
        match self {
            PortDensity::Auto => JsonValue::Str("Auto".to_string()),
            PortDensity::Fixed(n) => {
                let mut obj = JsonValue::obj();
                let mut inner = JsonValue::obj();
                inner.insert("n", JsonValue::Number(*n as f64));
                obj.insert("Fixed", inner);
                obj
            }
        }
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        if let Some(s) = v.as_str() {
            if s == "Auto" {
                return Ok(PortDensity::Auto);
            }
        }
        if let Some(obj) = v.as_object() {
            for (k, val) in obj {
                if k == "Fixed" {
                    let n = val.get("n").and_then(|x| x.as_u64()).unwrap_or(4) as u8;
                    return Ok(PortDensity::Fixed(n));
                }
            }
        }
        Ok(PortDensity::Auto)
    }
}

impl SymbolLayer {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("shape", self.shape.to_json());
        obj.insert("x", JsonValue::Number(self.x as f64));
        obj.insert("y", JsonValue::Number(self.y as f64));
        obj.insert("w", JsonValue::Number(self.w as f64));
        obj.insert("h", JsonValue::Number(self.h as f64));
        obj.insert("fill", self.fill.to_json());
        obj.insert("stroke", self.stroke.to_json());
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let shape = v.get("shape").map(ShapeKind::from_json).transpose()?.unwrap_or(ShapeKind::Rectangle);
        let x = v.get("x").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let y = v.get("y").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let w = v.get("w").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let h = v.get("h").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let fill = v.get("fill").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::WHITE);
        let stroke = v.get("stroke").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::SLATE_900);
        Ok(Self { shape, x, y, w, h, fill, stroke })
    }
}

impl FolderTreeItem {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("label", JsonValue::Str(self.label.clone()));
        obj.insert("depth", JsonValue::Number(self.depth as f64));
        obj.insert("is_folder", JsonValue::Bool(self.is_folder));
        obj.insert("expanded", JsonValue::Bool(self.expanded));
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let label = v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let depth = v.get("depth").and_then(|x| x.as_f64()).unwrap_or(0.0) as u8;
        let is_folder = v.get("is_folder").and_then(|x| x.as_bool()).unwrap_or(false);
        let expanded = v.get("expanded").and_then(|x| x.as_bool()).unwrap_or(false);
        Ok(Self { label, depth, is_folder, expanded })
    }
}

impl SymbolIcon {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            SymbolIcon::AwsEc2 => "AwsEc2".to_string(),
            SymbolIcon::AwsLambda => "AwsLambda".to_string(),
            SymbolIcon::AwsEcs => "AwsEcs".to_string(),
            SymbolIcon::AwsEks => "AwsEks".to_string(),
            SymbolIcon::AwsEcr => "AwsEcr".to_string(),
            SymbolIcon::AwsS3 => "AwsS3".to_string(),
            SymbolIcon::AwsRds => "AwsRds".to_string(),
            SymbolIcon::AwsDynamoDb => "AwsDynamoDb".to_string(),
            SymbolIcon::AwsElb => "AwsElb".to_string(),
            SymbolIcon::AwsVpc => "AwsVpc".to_string(),
            SymbolIcon::AwsCloudFront => "AwsCloudFront".to_string(),
            SymbolIcon::AwsRoute53 => "AwsRoute53".to_string(),
            SymbolIcon::AwsSqs => "AwsSqs".to_string(),
            SymbolIcon::AwsSns => "AwsSns".to_string(),
            SymbolIcon::AzureVm => "AzureVm".to_string(),
            SymbolIcon::AzureAppService => "AzureAppService".to_string(),
            SymbolIcon::AzureFunctions => "AzureFunctions".to_string(),
            SymbolIcon::GcpGke => "GcpGke".to_string(),
            SymbolIcon::Kubernetes => "Kubernetes".to_string(),
            SymbolIcon::Docker => "Docker".to_string(),
            SymbolIcon::Postgres => "Postgres".to_string(),
            SymbolIcon::Redis => "Redis".to_string(),
            SymbolIcon::Kafka => "Kafka".to_string(),
            SymbolIcon::Nginx => "Nginx".to_string(),
            SymbolIcon::User => "User".to_string(),
            SymbolIcon::Api => "Api".to_string(),
            _ => "AwsEc2".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("AwsEc2") => Ok(SymbolIcon::AwsEc2),
            Some("AwsLambda") => Ok(SymbolIcon::AwsLambda),
            Some("AwsEcs") => Ok(SymbolIcon::AwsEcs),
            Some("AwsEks") => Ok(SymbolIcon::AwsEks),
            Some("AwsEcr") => Ok(SymbolIcon::AwsEcr),
            Some("AwsS3") => Ok(SymbolIcon::AwsS3),
            Some("AwsRds") => Ok(SymbolIcon::AwsRds),
            Some("AwsDynamoDb") => Ok(SymbolIcon::AwsDynamoDb),
            Some("AwsElb") => Ok(SymbolIcon::AwsElb),
            Some("AwsVpc") => Ok(SymbolIcon::AwsVpc),
            Some("AwsCloudFront") => Ok(SymbolIcon::AwsCloudFront),
            Some("AwsRoute53") => Ok(SymbolIcon::AwsRoute53),
            Some("AwsSqs") => Ok(SymbolIcon::AwsSqs),
            Some("AwsSns") => Ok(SymbolIcon::AwsSns),
            Some("AzureVm") => Ok(SymbolIcon::AzureVm),
            Some("AzureAppService") => Ok(SymbolIcon::AzureAppService),
            Some("AzureFunctions") => Ok(SymbolIcon::AzureFunctions),
            Some("GcpGke") => Ok(SymbolIcon::GcpGke),
            Some("Kubernetes") => Ok(SymbolIcon::Kubernetes),
            Some("Docker") => Ok(SymbolIcon::Docker),
            Some("Postgres") => Ok(SymbolIcon::Postgres),
            Some("Redis") => Ok(SymbolIcon::Redis),
            Some("Kafka") => Ok(SymbolIcon::Kafka),
            Some("Nginx") => Ok(SymbolIcon::Nginx),
            Some("User") => Ok(SymbolIcon::User),
            Some("Api") => Ok(SymbolIcon::Api),
            _ => Ok(SymbolIcon::AwsEc2),
        }
    }
}

impl ShapeKind {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            ShapeKind::ReactFlowCard => "ReactFlowCard".to_string(),
            ShapeKind::Rectangle => "Rectangle".to_string(),
            ShapeKind::RoundedRect => "RoundedRect".to_string(),
            ShapeKind::Diamond => "Diamond".to_string(),
            ShapeKind::Ellipse => "Ellipse".to_string(),
            ShapeKind::Cylinder => "Cylinder".to_string(),
            ShapeKind::Parallelogram => "Parallelogram".to_string(),
            ShapeKind::Hexagon => "Hexagon".to_string(),
            ShapeKind::Cloud => "Cloud".to_string(),
            ShapeKind::Actor => "Actor".to_string(),
            ShapeKind::Document => "Document".to_string(),
            ShapeKind::Note => "Note".to_string(),
            ShapeKind::Callout => "Callout".to_string(),
            ShapeKind::Queue => "Queue".to_string(),
            ShapeKind::Server => "Server".to_string(),
            ShapeKind::Firewall => "Firewall".to_string(),
            ShapeKind::Shield => "Shield".to_string(),
            ShapeKind::GatewayXor => "GatewayXor".to_string(),
            ShapeKind::GatewayParallel => "GatewayParallel".to_string(),
            ShapeKind::TimerEvent => "TimerEvent".to_string(),
            ShapeKind::Package => "Package".to_string(),
            ShapeKind::Component => "Component".to_string(),
            ShapeKind::Interface => "Interface".to_string(),
            ShapeKind::BrowserWindow => "BrowserWindow".to_string(),
            ShapeKind::MobileScreen => "MobileScreen".to_string(),
            ShapeKind::Section => "Section".to_string(),
            ShapeKind::ImageNode => "ImageNode".to_string(),
            ShapeKind::FolderTree => "FolderTree".to_string(),
            ShapeKind::Collapsible => "Collapsible".to_string(),
            ShapeKind::Subprocess => "Subprocess".to_string(),
            ShapeKind::Delay => "Delay".to_string(),
            ShapeKind::ManualInput => "ManualInput".to_string(),
            ShapeKind::OffPage => "OffPage".to_string(),
            ShapeKind::Triangle => "Triangle".to_string(),
            ShapeKind::CustomSvg { .. } => "CustomSvg".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("ReactFlowCard") => Ok(ShapeKind::ReactFlowCard),
            Some("Rectangle") => Ok(ShapeKind::Rectangle),
            Some("RoundedRect") => Ok(ShapeKind::RoundedRect),
            Some("Diamond") => Ok(ShapeKind::Diamond),
            Some("Ellipse") => Ok(ShapeKind::Ellipse),
            Some("Cylinder") => Ok(ShapeKind::Cylinder),
            Some("Parallelogram") => Ok(ShapeKind::Parallelogram),
            Some("Hexagon") => Ok(ShapeKind::Hexagon),
            Some("Cloud") => Ok(ShapeKind::Cloud),
            Some("Actor") => Ok(ShapeKind::Actor),
            Some("Document") => Ok(ShapeKind::Document),
            Some("Note") => Ok(ShapeKind::Note),
            Some("Callout") => Ok(ShapeKind::Callout),
            Some("Queue") => Ok(ShapeKind::Queue),
            Some("Server") => Ok(ShapeKind::Server),
            Some("Firewall") => Ok(ShapeKind::Firewall),
            Some("Shield") => Ok(ShapeKind::Shield),
            Some("GatewayXor") => Ok(ShapeKind::GatewayXor),
            Some("GatewayParallel") => Ok(ShapeKind::GatewayParallel),
            Some("TimerEvent") => Ok(ShapeKind::TimerEvent),
            Some("Package") => Ok(ShapeKind::Package),
            Some("Component") => Ok(ShapeKind::Component),
            Some("Interface") => Ok(ShapeKind::Interface),
            Some("BrowserWindow") => Ok(ShapeKind::BrowserWindow),
            Some("MobileScreen") => Ok(ShapeKind::MobileScreen),
            Some("Section") => Ok(ShapeKind::Section),
            Some("ImageNode") => Ok(ShapeKind::ImageNode),
            Some("FolderTree") => Ok(ShapeKind::FolderTree),
            Some("Collapsible") => Ok(ShapeKind::Collapsible),
            Some("Subprocess") => Ok(ShapeKind::Subprocess),
            Some("Delay") => Ok(ShapeKind::Delay),
            Some("ManualInput") => Ok(ShapeKind::ManualInput),
            Some("OffPage") => Ok(ShapeKind::OffPage),
            Some("Triangle") => Ok(ShapeKind::Triangle),
            _ => Ok(ShapeKind::Rectangle),
        }
    }
}

impl PortSide {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            PortSide::Top => "Top".to_string(),
            PortSide::Bottom => "Bottom".to_string(),
            PortSide::Left => "Left".to_string(),
            PortSide::Right => "Right".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("Top") => Ok(PortSide::Top),
            Some("Bottom") => Ok(PortSide::Bottom),
            Some("Left") => Ok(PortSide::Left),
            Some("Right") => Ok(PortSide::Right),
            _ => Ok(PortSide::Top),
        }
    }
}

impl PortDirection {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            PortDirection::Input => "Input".to_string(),
            PortDirection::Output => "Output".to_string(),
            PortDirection::Bidirectional => "Bidirectional".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("Input") => Ok(PortDirection::Input),
            Some("Output") => Ok(PortDirection::Output),
            Some("Bidirectional") => Ok(PortDirection::Bidirectional),
            _ => Ok(PortDirection::Input),
        }
    }
}

impl Port {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Number(self.id as f64));
        obj.insert("name", JsonValue::Str(self.name.clone()));
        obj.insert("direction", self.direction.to_json());
        obj.insert("side", self.side.to_json());
        obj.insert("offset", JsonValue::Number(self.offset as f64));
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let id = v.get("id").and_then(|val| val.as_u64()).unwrap_or(0);
        let name = v.get("name").and_then(|val| val.as_str()).unwrap_or("").to_string();
        let direction = v.get("direction").map(PortDirection::from_json).transpose()?.unwrap_or(PortDirection::Input);
        let side = v.get("side").map(PortSide::from_json).transpose()?.unwrap_or(PortSide::Top);
        let offset = v.get("offset").and_then(|val| val.as_f32()).unwrap_or(0.5);
        Ok(Self { id, name, direction, side, offset })
    }
}

impl NodeStyle {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("fill", self.fill.to_json());
        if let Some(ref gt) = self.gradient_to {
            obj.insert("gradient_to", gt.to_json());
        } else {
            obj.insert("gradient_to", JsonValue::Null);
        }
        obj.insert("stroke", self.stroke.to_json());
        obj.insert("stroke_width", JsonValue::Number(self.stroke_width as f64));
        obj.insert("opacity", JsonValue::Number(self.opacity as f64));
        obj.insert("corner_radius", JsonValue::Number(self.corner_radius as f64));
        obj.insert("shadow_blur", JsonValue::Number(self.shadow_blur as f64));
        obj.insert("shadow_elevation", JsonValue::Number(self.shadow_elevation as f64));
        if let Some(ref hf) = self.header_fill {
            obj.insert("header_fill", hf.to_json());
        } else {
            obj.insert("header_fill", JsonValue::Null);
        }
        obj.insert("border_style", self.border_style.to_json());
        obj.insert("border_anim", JsonValue::Bool(self.border_anim));
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let fill = v.get("fill").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::WHITE);
        let gradient_to = match v.get("gradient_to") {
            Some(JsonValue::Null) | None => None,
            Some(gv) => ColorRgba::from_json(gv).ok(),
        };
        let stroke = v.get("stroke").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::SLATE_900);
        let stroke_width = v.get("stroke_width").and_then(|val| val.as_f32()).unwrap_or(1.5);
        let opacity = v.get("opacity").and_then(|val| val.as_f32()).unwrap_or(1.0);
        let corner_radius = v.get("corner_radius").and_then(|val| val.as_f32()).unwrap_or(10.0);
        let shadow_blur = v.get("shadow_blur").and_then(|val| val.as_f32()).unwrap_or(14.0);
        let shadow_elevation = v.get("shadow_elevation").and_then(|val| val.as_f32()).unwrap_or(4.0);
        let header_fill = match v.get("header_fill") {
            Some(JsonValue::Null) | None => None,
            Some(hv) => ColorRgba::from_json(hv).ok(),
        };
        let border_style = v.get("border_style").map(BorderStyle::from_json).transpose()?.unwrap_or_default();
        let border_anim = v.get("border_anim").and_then(|val| val.as_bool()).unwrap_or(false);
        Ok(Self {
            fill,
            gradient_to,
            stroke,
            stroke_width,
            opacity,
            corner_radius,
            shadow_blur,
            shadow_elevation,
            header_fill,
            border_style,
            border_anim,
        })
    }
}

impl TextAlign {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            TextAlign::Left => "Left".to_string(),
            TextAlign::Center => "Center".to_string(),
            TextAlign::Right => "Right".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("Left") => Ok(TextAlign::Left),
            Some("Center") => Ok(TextAlign::Center),
            Some("Right") => Ok(TextAlign::Right),
            _ => Ok(TextAlign::Center),
        }
    }
}

impl TextStyle {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("font_family", JsonValue::Str(self.font_family.clone()));
        obj.insert("font_weight", JsonValue::Number(self.font_weight as f64));
        obj.insert("font_size", JsonValue::Number(self.font_size as f64));
        obj.insert("align", self.align.to_json());
        obj.insert("color", self.color.to_json());
        obj.insert("padding", JsonValue::Number(self.padding as f64));
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let font_family = v.get("font_family").and_then(|val| val.as_str()).unwrap_or("Inter").to_string();
        let font_weight = v.get("font_weight").and_then(|val| val.as_f64()).unwrap_or(600.0) as u16;
        let font_size = v.get("font_size").and_then(|val| val.as_f32()).unwrap_or(14.0);
        let align = v.get("align").map(TextAlign::from_json).transpose()?.unwrap_or_default();
        let color = v.get("color").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::SLATE_900);
        let padding = v.get("padding").and_then(|val| val.as_f32()).unwrap_or(12.0);
        Ok(Self { font_family, font_weight, font_size, align, color, padding })
    }
}

impl Node {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Number(self.id as f64));
        obj.insert("title", JsonValue::Str(self.title.clone()));
        obj.insert("body", JsonValue::Str(self.body.clone()));
        
        let mut rect_obj = JsonValue::obj();
        rect_obj.insert("x", JsonValue::Number(self.bounds.x as f64));
        rect_obj.insert("y", JsonValue::Number(self.bounds.y as f64));
        rect_obj.insert("width", JsonValue::Number(self.bounds.width as f64));
        rect_obj.insert("height", JsonValue::Number(self.bounds.height as f64));
        obj.insert("bounds", rect_obj);

        obj.insert("rotation_deg", JsonValue::Number(self.rotation_deg as f64));
        obj.insert("shape", self.shape.to_json());
        obj.insert("style", self.style.to_json());
        obj.insert("text_style", self.text_style.to_json());

        let mut ports_arr = Vec::new();
        for p in &self.ports {
            ports_arr.push(p.to_json());
        }
        obj.insert("ports", JsonValue::Array(ports_arr));

        obj.insert("z_index", JsonValue::Number(self.z_index as f64));
        obj.insert("locked", JsonValue::Bool(self.locked));

        if let Some(gid) = self.group_id {
            obj.insert("group_id", JsonValue::Number(gid as f64));
        } else {
            obj.insert("group_id", JsonValue::Null);
        }

        if let Some(pid) = self.parent_id {
            obj.insert("parent_id", JsonValue::Number(pid as f64));
        } else {
            obj.insert("parent_id", JsonValue::Null);
        }

        obj.insert("visible", JsonValue::Bool(self.visible));
        obj.insert("is_section", JsonValue::Bool(self.is_section));
        obj.insert("port_density", self.port_density.to_json());
        obj.insert("collapsed", JsonValue::Bool(self.collapsed));

        let mut tree_arr = Vec::new();
        for ti in &self.tree_items {
            tree_arr.push(ti.to_json());
        }
        obj.insert("tree_items", JsonValue::Array(tree_arr));

        obj.insert("custom_layers", JsonValue::Array(self.custom_layers.iter().map(|l| l.to_json()).collect()));

        if let Some(ref icon) = self.icon {
            obj.insert("icon", icon.to_json());
        } else {
            obj.insert("icon", JsonValue::Null);
        }

        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let id = v.get("id").and_then(|val| val.as_u64()).unwrap_or(0);
        let title = v.get("title").and_then(|val| val.as_str()).unwrap_or("").to_string();
        let body = v.get("body").and_then(|val| val.as_str()).unwrap_or("").to_string();
        
        let rect_v = v.get("bounds");
        let rx = rect_v.and_then(|r| r.get("x")).and_then(|val| val.as_f32()).unwrap_or(0.0);
        let ry = rect_v.and_then(|r| r.get("y")).and_then(|val| val.as_f32()).unwrap_or(0.0);
        let rw = rect_v.and_then(|r| r.get("width")).and_then(|val| val.as_f32()).unwrap_or(120.0);
        let rh = rect_v.and_then(|r| r.get("height")).and_then(|val| val.as_f32()).unwrap_or(60.0);
        let bounds = Rect::new(rx, ry, rw, rh);

        let rotation_deg = v.get("rotation_deg").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let shape = v.get("shape").map(ShapeKind::from_json).transpose()?.unwrap_or(ShapeKind::ReactFlowCard);
        let style = v.get("style").map(NodeStyle::from_json).transpose()?.unwrap_or_default();
        let text_style = v.get("text_style").map(TextStyle::from_json).transpose()?.unwrap_or_default();

        let mut ports = Vec::new();
        if let Some(arr) = v.get("ports").and_then(|p| p.as_array()) {
            for pv in arr {
                if let Ok(port) = Port::from_json(pv) {
                    ports.push(port);
                }
            }
        }

        let z_index = v.get("z_index").and_then(|val| val.as_f64()).unwrap_or(0.0) as i32;
        let locked = v.get("locked").and_then(|val| val.as_bool()).unwrap_or(false);
        let group_id = v.get("group_id").and_then(|val| val.as_u64());
        let parent_id = v.get("parent_id").and_then(|val| val.as_u64());
        let visible = v.get("visible").and_then(|val| val.as_bool()).unwrap_or(true);
        let is_section = v.get("is_section").and_then(|val| val.as_bool()).unwrap_or(false);
        let port_density = v.get("port_density").map(PortDensity::from_json).transpose()?.unwrap_or_default();
        let collapsed = v.get("collapsed").and_then(|val| val.as_bool()).unwrap_or(false);

        let mut tree_items = Vec::new();
        if let Some(arr) = v.get("tree_items").and_then(|t| t.as_array()) {
            for tv in arr {
                if let Ok(ti) = FolderTreeItem::from_json(tv) {
                    tree_items.push(ti);
                }
            }
        }

        let mut custom_layers = Vec::new();
        if let Some(arr) = v.get("custom_layers").and_then(|l| l.as_array()) {
            for lv in arr {
                if let Ok(cl) = SymbolLayer::from_json(lv) {
                    custom_layers.push(cl);
                }
            }
        }

        let icon = match v.get("icon") {
            Some(JsonValue::Null) | None => None,
            Some(iv) => SymbolIcon::from_json(iv).ok(),
        };

        Ok(Self {
            id,
            title,
            body,
            bounds,
            rotation_deg,
            shape,
            style,
            text_style,
            ports,
            z_index,
            locked,
            group_id,
            parent_id,
            visible,
            is_section,
            port_density,
            collapsed,
            tree_items,
            image_data: None,
            custom_layers,
            icon,
        })
    }
}

impl EdgeKind {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            EdgeKind::Bezier => "Bezier".to_string(),
            EdgeKind::SmoothStep => "SmoothStep".to_string(),
            EdgeKind::Straight => "Straight".to_string(),
            EdgeKind::Orthogonal => "Orthogonal".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("Bezier") => Ok(EdgeKind::Bezier),
            Some("SmoothStep") => Ok(EdgeKind::SmoothStep),
            Some("Straight") => Ok(EdgeKind::Straight),
            Some("Orthogonal") => Ok(EdgeKind::Orthogonal),
            _ => Ok(EdgeKind::Bezier),
        }
    }
}

impl EdgeArrowStyle {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            EdgeArrowStyle::OneWay => "OneWay".to_string(),
            EdgeArrowStyle::TwoWay => "TwoWay".to_string(),
            EdgeArrowStyle::None => "None".to_string(),
            EdgeArrowStyle::Open => "Open".to_string(),
            EdgeArrowStyle::Diamond => "Diamond".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("OneWay") => Ok(EdgeArrowStyle::OneWay),
            Some("TwoWay") => Ok(EdgeArrowStyle::TwoWay),
            Some("None") => Ok(EdgeArrowStyle::None),
            Some("Open") => Ok(EdgeArrowStyle::Open),
            Some("Diamond") => Ok(EdgeArrowStyle::Diamond),
            _ => Ok(EdgeArrowStyle::OneWay),
        }
    }
}

impl EdgeLabelPlacement {
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Str(match self {
            EdgeLabelPlacement::Center => "Center".to_string(),
            EdgeLabelPlacement::Above => "Above".to_string(),
            EdgeLabelPlacement::Below => "Below".to_string(),
            EdgeLabelPlacement::AlongPath => "AlongPath".to_string(),
        })
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        match v.as_str() {
            Some("Center") => Ok(EdgeLabelPlacement::Center),
            Some("Above") => Ok(EdgeLabelPlacement::Above),
            Some("Below") => Ok(EdgeLabelPlacement::Below),
            Some("AlongPath") => Ok(EdgeLabelPlacement::AlongPath),
            _ => Ok(EdgeLabelPlacement::AlongPath),
        }
    }
}

impl EdgeLabelStyle {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("font_size", JsonValue::Number(self.font_size as f64));
        obj.insert("text_color", self.text_color.to_json());
        obj.insert("bg_color", self.bg_color.to_json());
        obj.insert("show_bg", JsonValue::Bool(self.show_bg));
        obj.insert("position", JsonValue::Number(self.position as f64));
        obj.insert("offset_y", JsonValue::Number(self.offset_y as f64));
        obj.insert("placement", self.placement.to_json());
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let font_size = v.get("font_size").and_then(|val| val.as_f32()).unwrap_or(11.5);
        let text_color = v.get("text_color").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::SLATE_900);
        let bg_color = v.get("bg_color").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::WHITE);
        let show_bg = v.get("show_bg").and_then(|val| val.as_bool()).unwrap_or(false);
        let position = v.get("position").and_then(|val| val.as_f32()).unwrap_or(0.5);
        let offset_y = v.get("offset_y").and_then(|val| val.as_f32()).unwrap_or(0.0);
        let placement = v.get("placement").map(EdgeLabelPlacement::from_json).transpose()?.unwrap_or_default();
        Ok(Self { font_size, text_color, bg_color, show_bg, position, offset_y, placement })
    }
}

impl EdgeAnimation {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        match self {
            EdgeAnimation::None => {
                obj.insert("type", JsonValue::Str("None".to_string()));
            }
            EdgeAnimation::MarchingAnts { speed, dash_length, gap_length, reverse } => {
                let mut inner = JsonValue::obj();
                inner.insert("speed", JsonValue::Number(*speed as f64));
                inner.insert("dash_length", JsonValue::Number(*dash_length as f64));
                inner.insert("gap_length", JsonValue::Number(*gap_length as f64));
                inner.insert("reverse", JsonValue::Bool(*reverse));
                obj.insert("MarchingAnts", inner);
            }
            EdgeAnimation::PulseParticles { speed, particle_count, radius, color } => {
                let mut inner = JsonValue::obj();
                inner.insert("speed", JsonValue::Number(*speed as f64));
                inner.insert("particle_count", JsonValue::Number(*particle_count as f64));
                inner.insert("radius", JsonValue::Number(*radius as f64));
                inner.insert("color", color.to_json());
                obj.insert("PulseParticles", inner);
            }
        }
        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        if let Some(s) = v.as_str() {
            if s == "None" {
                return Ok(EdgeAnimation::None);
            }
        }
        if let Some(obj) = v.as_object() {
            for (k, val) in obj {
                if k == "MarchingAnts" {
                    let speed = val.get("speed").and_then(|x| x.as_f32()).unwrap_or(1.0);
                    let dash_length = val.get("dash_length").and_then(|x| x.as_f32()).unwrap_or(6.0);
                    let gap_length = val.get("gap_length").and_then(|x| x.as_f32()).unwrap_or(4.0);
                    let reverse = val.get("reverse").and_then(|x| x.as_bool()).unwrap_or(false);
                    return Ok(EdgeAnimation::MarchingAnts { speed, dash_length, gap_length, reverse });
                } else if k == "PulseParticles" {
                    let speed = val.get("speed").and_then(|x| x.as_f32()).unwrap_or(1.0);
                    let particle_count = val.get("particle_count").and_then(|x| x.as_f64()).unwrap_or(3.0) as u32;
                    let radius = val.get("radius").and_then(|x| x.as_f32()).unwrap_or(4.0);
                    let color = val.get("color").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::INDIGO_500);
                    return Ok(EdgeAnimation::PulseParticles { speed, particle_count, radius, color });
                }
            }
        }
        Ok(EdgeAnimation::None)
    }
}

impl Edge {
    pub fn to_json(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Number(self.id as f64));
        obj.insert("source_node", JsonValue::Number(self.source_node as f64));
        
        if let Some(sp) = self.source_port {
            obj.insert("source_port", JsonValue::Number(sp as f64));
        } else {
            obj.insert("source_port", JsonValue::Null);
        }

        obj.insert("target_node", JsonValue::Number(self.target_node as f64));

        if let Some(tp) = self.target_port {
            obj.insert("target_port", JsonValue::Number(tp as f64));
        } else {
            obj.insert("target_port", JsonValue::Null);
        }

        let mut waypoints_arr = Vec::new();
        for wp in &self.waypoints {
            waypoints_arr.push(wp.to_json());
        }
        obj.insert("waypoints", JsonValue::Array(waypoints_arr));

        obj.insert("kind", self.kind.to_json());
        obj.insert("arrow", self.arrow.to_json());
        obj.insert("label", JsonValue::Str(self.label.clone()));
        obj.insert("label_style", self.label_style.to_json());
        obj.insert("stroke", self.stroke.to_json());
        obj.insert("stroke_width", JsonValue::Number(self.stroke_width as f64));
        obj.insert("animation", self.animation.to_json());
        obj.insert("z_index", JsonValue::Number(self.z_index as f64));

        obj
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let id = v.get("id").and_then(|val| val.as_u64()).unwrap_or(0);
        let source_node = v.get("source_node").and_then(|val| val.as_u64()).unwrap_or(0);
        let source_port = v.get("source_port").and_then(|val| val.as_u64());
        let target_node = v.get("target_node").and_then(|val| val.as_u64()).unwrap_or(0);
        let target_port = v.get("target_port").and_then(|val| val.as_u64());

        let mut waypoints = Vec::new();
        if let Some(arr) = v.get("waypoints").and_then(|w| w.as_array()) {
            for wpv in arr {
                if let Ok(pt) = Point::from_json(wpv) {
                    waypoints.push(pt);
                }
            }
        }

        let kind = v.get("kind").map(EdgeKind::from_json).transpose()?.unwrap_or(EdgeKind::Bezier);
        let arrow = v.get("arrow").map(EdgeArrowStyle::from_json).transpose()?.unwrap_or_default();
        let label = v.get("label").and_then(|val| val.as_str()).unwrap_or("").to_string();
        let label_style = v.get("label_style").map(EdgeLabelStyle::from_json).transpose()?.unwrap_or_default();
        let stroke = v.get("stroke").map(ColorRgba::from_json).transpose()?.unwrap_or(ColorRgba::INDIGO_500);
        let stroke_width = v.get("stroke_width").and_then(|val| val.as_f32()).unwrap_or(2.0);
        let animation = v.get("animation").map(EdgeAnimation::from_json).transpose()?.unwrap_or(EdgeAnimation::None);
        let z_index = v.get("z_index").and_then(|val| val.as_f64()).unwrap_or(0.0) as i32;

        Ok(Self {
            id,
            source_node,
            source_port,
            target_node,
            target_port,
            waypoints,
            kind,
            arrow,
            label,
            label_style,
            stroke,
            stroke_width,
            animation,
            z_index,
        })
    }
}
