//! The NextLease mark and Lucide icons (ISC license) embedded individually,
//! plus the component library's default set.
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

gpui_kit::assets::icon_assets!(pub AppIcons, [
    LayoutDashboard, Building2, Users, Receipt, Wrench, HardHat, BriefcaseBusiness, Landmark, ChartColumn, Settings,
    Search, Plus, HandCoins, Wallet, ClipboardCheck, DoorOpen, KeyRound, Printer, Upload, Download, Hammer, Banknote,
    Scale, CircleCheck, TriangleAlert, Camera, Paperclip, ArrowLeft, ArrowRight, ChevronRight, ChevronLeft, ChevronDown,
    House, Calendar, Phone, Mail, Trash, Pencil, X, Sparkles, Database, ShieldCheck, RotateCcw, FolderOpen, FileText,
    Coins, PiggyBank, CalendarClock, UserPlus, Check, Info, Lock, FileSpreadsheet, ArrowUpRight, CircleDollarSign,
    ClipboardList, BookOpenCheck, UserRound, ListChecks, BedDouble, Bath, Ruler, CircleAlert, Archive, Command,
    CornerDownLeft, Funnel, Clock, Square, SquareCheck, Minus, Eye, Building, ExternalLink, Image, TrendingUp, Send,
]);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "brand/mark.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!("../../assets/brand/mark.svg"))));
        }
        if let Some(bytes) = AppIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = gpui_kit::assets::Assets.list(path)?;
        names.extend(AppIcons.list(path)?);
        Ok(names)
    }
}
